//! Живой локальный HTTPS и настоящий APK. Установщик телефона не имитируется.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use updater::{ABI, Action, Device, InstallStatus, Manifest, Package, Platform, Updater, View};

const APK: &str = "dist/NaVylet-v0.1.1-e2e-arm64-v8a.apk";

struct Local {
    root: PathBuf,
    pin: String,
    reference: String,
}

fn digest(path: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

impl Local {
    fn profile(&self, version_code: u64) -> Package {
        Package {
            package: "com.yavasilek.navylet.e2e".into(),
            version_name: format!("0.1.{}", version_code - 1),
            version_code,
            min_sdk: 26,
            debuggable: false,
            signers: vec![self.pin.clone()],
            has_library: true,
        }
    }
}

impl Platform for Local {
    fn device(&self) -> Result<Device, String> {
        Ok(Device {
            installed: self.profile(1),
            api: 35,
            abis: vec![ABI.into()],
            free_bytes: 2 * 1024 * 1024 * 1024,
            cache_dir: self.root.clone(),
            files_dir: self.root.clone(),
        })
    }
    fn inspect(&self, path: &Path) -> Result<Package, String> {
        if digest(path).map_err(|e| e.to_string())? != self.reference {
            return Err("Байты отличаются от проверенного APK".into());
        }
        Ok(self.profile(2))
    }
    fn status(&self) -> Result<InstallStatus, String> {
        Ok(InstallStatus::None)
    }
    fn settings(&self) -> Result<(), String> {
        Err("Нет настроек Android".into())
    }
    fn can_install(&self) -> Result<bool, String> {
        Ok(false)
    }
    fn install(&self, _: &Path, _: &Manifest, _: u64) -> Result<(), String> {
        Err("Установщик требует телефон".into())
    }
}

fn wait(updater: &mut Updater, target: Action) -> Result<View, String> {
    let started = Instant::now();
    loop {
        updater.poll();
        let view = updater.view();
        if view.actions.iter().any(|(a, _)| *a == target) {
            println!("{}", view.title);
            return Ok(view);
        }
        if view.actions.iter().any(|(a, _)| *a != Action::Cancel)
            || started.elapsed() > Duration::from_secs(180)
        {
            return Err(view.text);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if option_env!("NAVYLET_E2E_ORIGIN") != Some("https://localhost")
        || option_env!("NAVYLET_E2E_CA_PEM")
            .unwrap_or_default()
            .is_empty()
    {
        return Err("Запустите scripts/Start-TestFeed.ps1 -RustCheck".into());
    }
    let scratch = tempfile::tempdir()?;
    let platform = Arc::new(Local {
        root: scratch.path().into(),
        pin: option_env!("NAVYLET_E2E_SIGNER_SHA256")
            .ok_or("Нет отпечатка E2E")?
            .to_string(),
        reference: digest(Path::new(APK))?,
    });
    let mut updater = Updater::new(platform.clone());
    wait(&mut updater, Action::Check)?;
    updater.act(Action::Check);
    wait(&mut updater, Action::Download)?;
    updater.act(Action::Later);
    updater.act(Action::Check);
    wait(&mut updater, Action::Download)?;
    updater.act(Action::Download);
    let view = wait(&mut updater, Action::Install)?;
    if !view.title.contains("0.1.1") {
        return Err("Неверная версия".into());
    }
    println!(
        "Rust получил APK по HTTPS. SHA-256 совпал с локальным файлом. Данные PackageManager заданы фикстурой. Установка не запускалась."
    );
    Ok(())
}
