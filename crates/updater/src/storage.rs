//! Внутреннее хранилище. Корни передаёт адаптер ОС, не сеть.
use crate::network::{INVALID, STORAGE, Selection};
use crate::{Context, Decision, Device, Manifest, Package, Platform};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const RECEIPT: &str = "ready.json";
const CHECK: &str = "check.json";
pub(crate) const TTL: u64 = 24 * 60 * 60;
pub(crate) const RESERVE: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Offer {
    pub selected: Selection,
    pub manifest: Manifest,
}

impl Offer {
    pub(crate) fn decision(
        &self,
        device: &Device,
        package: &str,
        pin: &str,
    ) -> Result<Decision, String> {
        let apk = &self.selected.apk;
        if !self.selected.valid()
            || !apk.matches(&self.manifest.sha256)
            || device.installed.package != package
        {
            return Err(INVALID.into());
        }
        let ctx = Context {
            installed_code: device.installed.version_code,
            device_api: device.api,
            device_abis: device.abis.clone(),
            expected_tag: self.selected.tag.clone(),
            asset_name: apk.name.clone(),
            asset_size: apk.size,
            pinned_signer_sha256: pin.into(),
        };
        let decision = self.manifest.decide(package, &ctx);
        match decision {
            Decision::OfferDownload if trusted(&device.installed, pin) => Ok(decision),
            Decision::NoUpdate | Decision::IncompatibleDevice => Ok(decision),
            _ => Err(INVALID.into()),
        }
    }

    pub(crate) fn eligible(&self, device: &Device, package: &str, pin: &str) -> bool {
        matches!(
            self.decision(device, package, pin),
            Ok(Decision::OfferDownload)
        )
    }

    pub(crate) fn verify_package(
        &self,
        platform: &dyn Platform,
        file: &Path,
        pin: &str,
    ) -> Result<(), String> {
        let apk = platform.inspect(file).map_err(|_| INVALID)?;
        let m = &self.manifest;
        if !trusted(&apk, pin)
            || apk.package != m.application_id
            || apk.version_code != m.version_code
            || apk.version_name != m.version_name
            || apk.min_sdk != m.min_sdk
            || m.signer_sha256 != pin
        {
            return Err(INVALID.into());
        }
        Ok(())
    }
}

fn trusted(package: &Package, pin: &str) -> bool {
    !package.debuggable
        && package.has_library
        && package.signers.len() == 1
        && package.signers[0] == pin
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Check {
    pub origin: String,
    pub etag: String,
    pub at: u64,
    pub offer: Offer,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Ready {
    pub origin: String,
    pub operation: u64,
    pub at: u64,
    pub offer: Offer,
}

pub(crate) struct Store {
    files: PathBuf,
    cache: PathBuf,
}

impl Store {
    pub(crate) fn new(device: &Device) -> Result<Self, String> {
        let files = device.files_dir.join("navylet-updates");
        let cache = device.cache_dir.join("navylet-payload");
        fs::create_dir_all(&files)
            .and_then(|_| fs::create_dir_all(&cache))
            .map_err(|_| STORAGE)?;
        Ok(Self { files, cache })
    }

    // Префикс защищает от усечённой или испорченной записи.
    // Источник доверия к подписи остаётся в приложении.
    fn read<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let file = File::open(self.files.join(name)).ok()?;
        if file.metadata().ok()?.len() > 256 * 1024 {
            return None;
        }
        let mut data = Vec::new();
        file.take(256 * 1024 + 1).read_to_end(&mut data).ok()?;
        let (hash, bytes) = data.split_at_checked(32)?;
        if hash != &Sha256::digest(bytes)[..] {
            return None;
        }
        serde_json::from_slice(bytes).ok()
    }

    fn write(&self, name: &str, data: &impl Serialize) -> Result<(), String> {
        let bytes = serde_json::to_vec(data).map_err(|_| STORAGE)?;
        let tmp = self.files.join(format!("{name}.tmp"));
        {
            let mut file = File::create(&tmp).map_err(|_| STORAGE)?;
            file.write_all(&Sha256::digest(&bytes))
                .and_then(|_| file.write_all(&bytes))
                .and_then(|_| file.sync_all())
                .map_err(|_| STORAGE)?;
        }
        fs::rename(&tmp, self.files.join(name)).map_err(|_| STORAGE.to_owned())
    }

    pub(crate) fn load_check(&self, origin: &str) -> Option<Check> {
        self.read::<Check>(CHECK).filter(|c| {
            c.origin == origin
                && c.etag.len() <= 512
                && !c.etag.chars().any(char::is_control)
                && c.offer.selected.valid()
        })
    }

    pub(crate) fn save_check(&self, check: &Check) -> Result<(), String> {
        self.write(CHECK, check)
    }

    pub(crate) fn load_ready(&self, origin: &str, now: u64) -> Option<Ready> {
        self.read::<Ready>(RECEIPT).filter(|r| {
            r.origin == origin
                && r.at <= now
                && now - r.at < TTL
                && self
                    .apk(r.operation)
                    .metadata()
                    .is_ok_and(|meta| meta.len() == r.offer.manifest.size_bytes)
        })
    }

    pub(crate) fn save_ready(&self, ready: &Ready) -> Result<(), String> {
        self.write(RECEIPT, ready)
    }

    pub(crate) fn apk(&self, id: u64) -> PathBuf {
        self.cache.join(format!("payload-{id}.apk"))
    }

    pub(crate) fn part(&self, id: u64) -> PathBuf {
        self.cache.join(format!("payload-{id}.part"))
    }

    pub(crate) fn cleanup(&self, retain: Option<u64>) {
        if retain.is_none() {
            let _ = fs::remove_file(self.files.join(RECEIPT));
        }
        if let Ok(files) = fs::read_dir(&self.cache) {
            for entry in files.flatten() {
                let name = entry.file_name();
                let Some(rest) = name.to_str().and_then(|s| s.strip_prefix("payload-")) else {
                    continue;
                };
                let Some((number, ext)) = rest.split_once('.') else {
                    continue;
                };
                let Ok(id) = number.parse::<u64>() else {
                    continue;
                };
                if ext == "part" || (ext == "apk" && retain != Some(id)) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

pub(crate) struct Incomplete(pub PathBuf);

impl Drop for Incomplete {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

pub(crate) fn verify_file(path: &Path, offer: &Offer) -> Result<(), String> {
    let mut reader = File::open(path)
        .map_err(|_| INVALID)?
        .take(offer.manifest.size_bytes + 1);
    let mut sha = Sha256::new();
    let written = std::io::copy(&mut reader, &mut sha).map_err(|_| INVALID)?;
    let hash = format!("{:x}", sha.finalize());
    if written != offer.manifest.size_bytes
        || hash != offer.manifest.sha256
        || !offer.selected.apk.matches(&hash)
    {
        return Err(INVALID.into());
    }
    Ok(())
}
