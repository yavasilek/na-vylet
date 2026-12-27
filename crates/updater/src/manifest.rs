use serde::{Deserialize, Serialize};

pub const STABLE_PACKAGE: &str = "com.yavasilek.navylet";
pub const ABI: &str = "arm64-v8a";
pub const MAX_APK: u64 = 512 * 1024 * 1024;
pub const MAX_MANIFEST: u64 = 64 * 1024;
pub const MAX_CODE: u64 = 2_100_000_000;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    pub schema_version: u32,
    pub channel: String,
    pub tag: String,
    pub version_name: String,
    pub version_code: u64,
    pub application_id: String,
    pub min_sdk: u32,
    pub abi: String,
    pub apk_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub signer_sha256: String,
    pub commit: String,
    pub notes_ru: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    pub installed_code: u64,
    pub device_api: u32,
    pub device_abis: Vec<String>,
    pub expected_tag: String,
    pub asset_name: String,
    pub asset_size: u64,
    pub pinned_signer_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    InvalidSchema,
    MetadataMismatch,
    NoUpdate,
    IncompatibleDevice,
    SignerMismatch,
    OfferDownload,
}

pub fn valid_version(version: &str) -> bool {
    version.len() <= 32
        && version.split('.').count() == 3
        && version.split('.').all(|n| {
            !n.is_empty()
                && (n.len() == 1 || !n.starts_with('0'))
                && n.bytes().all(|b| b.is_ascii_digit())
        })
}

pub fn valid_tag(tag: &str) -> bool {
    tag.strip_prefix('v').is_some_and(valid_version)
}

pub fn apk_name(tag: &str) -> String {
    format!("NaVylet-{tag}-{ABI}.apk")
}

pub fn lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn apk_filename_valid(name: &str) -> bool {
    name.len() <= 80
        && name
            .strip_prefix("NaVylet-")
            .and_then(|n| n.strip_suffix("-arm64-v8a.apk"))
            .is_some_and(valid_tag)
}

impl Manifest {
    /// Десериализация напрямую в struct отвергает в том числе повторные поля.
    /// Не пропускать через serde_json::Value до этой проверки.
    pub fn parse(bytes: &[u8], package: &str) -> Result<Self, Decision> {
        if bytes.len() > MAX_MANIFEST as usize
            || bytes.iter().copied().find(|b| !b.is_ascii_whitespace()) != Some(b'{')
        {
            return Err(Decision::InvalidSchema);
        }
        let manifest: Self = serde_json::from_slice(bytes).map_err(|_| Decision::InvalidSchema)?;
        manifest.schema(package)?;
        Ok(manifest)
    }

    fn schema(&self, package: &str) -> Result<(), Decision> {
        if self.schema_version != 1
            || self.channel != "stable"
            || self.application_id != package
            || self.abi != ABI
            || !valid_tag(&self.tag)
            || !valid_version(&self.version_name)
            || !(1..=MAX_CODE).contains(&self.version_code)
            || !(26..=1000).contains(&self.min_sdk)
            || !apk_filename_valid(&self.apk_name)
            || !(1..=MAX_APK).contains(&self.size_bytes)
            || !lower_hex(&self.sha256, 64)
            || !lower_hex(&self.signer_sha256, 64)
            || !lower_hex(&self.commit, 40)
            || !(1..=5).contains(&self.notes_ru.len())
            || self.notes_ru.iter().any(|note| {
                !(1..=180).contains(&note.chars().count())
                    || note.chars().any(|ch| ch <= '\x1f' || ch == '\x7f')
            })
        {
            return Err(Decision::InvalidSchema);
        }
        Ok(())
    }

    pub fn decide(&self, package: &str, ctx: &Context) -> Decision {
        if self.schema(package).is_err() {
            Decision::InvalidSchema
        } else if self.tag != ctx.expected_tag
            || self.tag.strip_prefix('v') != Some(&self.version_name)
            || self.apk_name != ctx.asset_name
            || self.apk_name != apk_name(&self.tag)
            || self.size_bytes != ctx.asset_size
        {
            Decision::MetadataMismatch
        } else if self.version_code <= ctx.installed_code {
            Decision::NoUpdate
        } else if self.min_sdk > ctx.device_api || !ctx.device_abis.contains(&self.abi) {
            Decision::IncompatibleDevice
        } else if self.signer_sha256 != ctx.pinned_signer_sha256 {
            Decision::SignerMismatch
        } else {
            Decision::OfferDownload
        }
    }
}
