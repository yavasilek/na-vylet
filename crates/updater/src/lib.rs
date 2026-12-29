//! На вылет. Проверка версии, загрузка и установка только по команде взрослого.

use serde::Deserialize;
use std::path::{Path, PathBuf};

mod manifest;
pub use manifest::*;
mod controller;
mod network;
mod service;
mod storage;
pub use controller::{Action, Updater, View};
#[cfg(not(target_os = "android"))]
pub use network::verify_published;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Deserialize)]
pub struct Device {
    pub installed: Package,
    pub api: u32,
    pub abis: Vec<String>,
    pub free_bytes: u64,
    pub cache_dir: PathBuf,
    pub files_dir: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Package {
    pub package: String,
    pub version_name: String,
    pub version_code: u64,
    pub min_sdk: u32,
    pub debuggable: bool,
    pub signers: Vec<String>,
    pub has_library: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InstallStatus {
    None,
    Pending,
    Installed,
    Failed(String),
}

/// Все вызовы идут из рабочего потока. Android проверяет статус сессии
/// и реальный versionCode даже после замены APK с остановкой процесса.
pub trait Platform: Send + Sync + 'static {
    /// Only for a download explicitly started in the parents' screen.
    fn download_progress(&self, _operation: u64, _done: u64, _total: u64) {}
    fn download_finished(&self, _operation: u64) {}
    fn notification_settings(&self) {}
    fn device(&self) -> Result<Device, String>;
    fn inspect(&self, apk: &Path) -> Result<Package, String>;
    fn can_install(&self) -> Result<bool, String>;
    fn settings(&self) -> Result<(), String>;
    /// Перед commit перепроверить длину и SHA-256 на потоке Session.openWrite.
    fn install(&self, apk: &Path, manifest: &Manifest, operation_id: u64) -> Result<(), String>;
    fn status(&self) -> Result<InstallStatus, String>;
}
