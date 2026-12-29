//! Внутреннее хранилище. Корни передаёт адаптер ОС, не сеть.
use crate::network::{INVALID, STORAGE, Selection};
use crate::{Context, Decision, Device, Manifest, Package, Platform};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

const RECEIPT: &str = "ready.json";
const PARTIAL: &str = "partial.json";
const CHECKPOINT_BYTES: u64 = 2 * 1024 * 1024;
const CHECK: &str = "check.json";
pub(crate) const TTL: u64 = 24 * 60 * 60;
pub(crate) const RESERVE: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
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

#[derive(Deserialize, Serialize)]
pub(crate) struct Partial {
    origin: String,
    offer: Offer,
    at: u64,
    pub operation: u64,
    pub bytes: u64,
    hash: String,
}

/// Восстанавливаем только синхронизированный префикс. Завершение процесса
/// между записью файла и сменой квитанции оставляет безопасный лишний хвост.
pub(crate) struct Stage<'a> {
    store: &'a Store,
    file: File,
    partial: Partial,
    saved: u64,
    sha: Sha256,
}

impl Stage<'_> {
    pub(crate) fn bytes(&self) -> u64 {
        self.partial.bytes
    }

    pub(crate) fn restart(&mut self) -> Result<(), String> {
        self.file
            .set_len(0)
            .and_then(|_| self.file.rewind())
            .map_err(|_| STORAGE)?;
        self.sha = Sha256::new();
        self.saved = 0;
        self.partial.bytes = 0;
        Ok(())
    }

    pub(crate) fn append(&mut self, chunk: &[u8]) -> Result<(), String> {
        if chunk.len() as u64 > self.partial.offer.manifest.size_bytes - self.bytes() {
            return Err(INVALID.into());
        }
        self.file.write_all(chunk).map_err(|_| STORAGE)?;
        self.sha.update(chunk);
        self.partial.bytes += chunk.len() as u64;
        if self.saved == 0 || self.bytes() - self.saved >= CHECKPOINT_BYTES {
            self.checkpoint()?;
        }
        Ok(())
    }

    pub(crate) fn checkpoint(&mut self) -> Result<(), String> {
        if self.saved != self.bytes() && self.bytes() < self.partial.offer.manifest.size_bytes {
            self.file.sync_data().map_err(|_| STORAGE)?;
            self.partial.hash = format!("{:x}", self.sha.clone().finalize());
            self.store.write(PARTIAL, &self.partial)?;
            self.saved = self.bytes();
        }
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<(), String> {
        let hash = format!("{:x}", self.sha.finalize());
        let offer = &self.partial.offer;
        if self.partial.bytes != offer.manifest.size_bytes
            || hash != offer.manifest.sha256
            || !offer.selected.apk.matches(&hash)
        {
            return Err(INVALID.into());
        }
        self.file.sync_all().map_err(|_| STORAGE.to_string())
    }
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

    pub(crate) fn load_partial(&self, origin: &str, offer: &Offer, now: u64) -> Option<Partial> {
        self.read::<Partial>(PARTIAL).filter(|p| {
            p.origin == origin
                && &p.offer == offer
                && p.at <= now
                && now - p.at < TTL
                && (1..offer.manifest.size_bytes).contains(&p.bytes)
                && self.part(p.operation).symlink_metadata().is_ok_and(|m| {
                    m.is_file() && (p.bytes..=offer.manifest.size_bytes).contains(&m.len())
                })
        })
    }

    pub(crate) fn stage(
        &self,
        origin: &str,
        offer: &Offer,
        operation: u64,
        now: u64,
        resume: Option<Partial>,
    ) -> Result<Stage<'_>, String> {
        let mut sha = Sha256::new();
        let partial = resume.unwrap_or_else(|| Partial {
            origin: origin.into(),
            offer: offer.clone(),
            at: now,
            operation,
            bytes: 0,
            hash: String::new(),
        });
        let mut file = File::options()
            .read(true)
            .write(true)
            .create_new(partial.bytes == 0)
            .open(self.part(partial.operation))
            .map_err(|_| STORAGE)?;
        if partial.bytes > 0 {
            let mut reader = (&mut file).take(partial.bytes);
            if std::io::copy(&mut reader, &mut sha).map_err(|_| INVALID)? != partial.bytes
                || format!("{:x}", sha.clone().finalize()) != partial.hash
            {
                return Err(INVALID.into());
            }
            file.set_len(partial.bytes).map_err(|_| STORAGE)?;
        }
        Ok(Stage {
            store: self,
            file,
            saved: partial.bytes,
            partial,
            sha,
        })
    }

    pub(crate) fn apk(&self, id: u64) -> PathBuf {
        self.cache.join(format!("payload-{id}.apk"))
    }

    pub(crate) fn part(&self, id: u64) -> PathBuf {
        self.cache.join(format!("payload-{id}.part"))
    }

    pub(crate) fn cleanup(&self, retain: Option<u64>) {
        self.cleanup_except(retain, None);
    }

    pub(crate) fn discard_partial(&self) {
        if let Some(p) = self.read::<Partial>(PARTIAL) {
            let _ = fs::remove_file(self.part(p.operation));
        }
        let _ = fs::remove_file(self.files.join(PARTIAL));
    }

    pub(crate) fn cleanup_except(&self, retain: Option<u64>, partial: Option<u64>) {
        if retain.is_none() {
            let _ = fs::remove_file(self.files.join(RECEIPT));
        }
        if partial.is_none() {
            let _ = fs::remove_file(self.files.join(PARTIAL));
        }
        let _ = fs::remove_file(self.files.join(format!("{PARTIAL}.tmp")));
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
                if (ext == "part" && partial != Some(id)) || (ext == "apk" && retain != Some(id)) {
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
