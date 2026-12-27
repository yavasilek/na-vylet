use super::{Release, Result, head, property, require};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;
use updater::{ABI, Context, Decision, MAX_APK, Manifest, STABLE_PACKAGE, apk_name, lower_hex};

const TEST_PACKAGE: &str = "com.yavasilek.navylet.e2e";

pub(crate) fn signer(test: bool) -> Result<String> {
    let key = if test {
        "NAVYLET_E2E_SIGNER_SHA256"
    } else {
        "NAVYLET_SIGNER_SHA256"
    };
    let pin = env::var(key).map_err(|_| format!("Не задан {key}"))?;
    let other = if test {
        "NAVYLET_SIGNER_SHA256"
    } else {
        "NAVYLET_E2E_SIGNER_SHA256"
    };
    require(
        lower_hex(&pin, 64)
            && !pin.as_bytes().windows(2).all(|w| w[0] == w[1])
            && env::var(other).as_ref() != Ok(&pin),
        "Нужен отдельный проверенный SHA-256 издателя, фикстуры не подходят",
    )?;
    Ok(pin)
}

pub(crate) fn hash(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn from_apk(release: &Release, commit: &str, apk: &Path, test: bool) -> Result<Manifest> {
    let pin = signer(test)?;
    let package = if test { TEST_PACKAGE } else { STABLE_PACKAGE };
    let metadata = fs::symlink_metadata(apk)?;
    require(
        metadata.is_file() && (1..=MAX_APK).contains(&metadata.len()),
        "Не найден самостоятельный APK подходящего размера",
    )?;
    let mut check = Command::new("pwsh");
    check
        .args([
            "-NoProfile",
            "-File",
            "scripts/Test-Android.ps1",
            "-Variant",
            if test { "E2e" } else { "Release" },
        ])
        .arg("-Apk")
        .arg(apk)
        .arg("-SignerSha256")
        .arg(&pin);
    if test {
        check.args(["-TestVersion", "0.1.1"]);
    }
    let result = check.output()?;
    if !result.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&result.stderr));
        return Err("Test-Android.ps1 не подтвердил APK".into());
    }
    let summary = String::from_utf8(result.stdout)?;
    let min_sdk = property(&summary, "MIN_SDK")?.parse::<u32>()?;
    let sha256 = hash(apk)?;
    require(
        property(&summary, "VERSION_NAME")? == release.version
            && property(&summary, "VERSION_CODE")? == release.code.to_string()
            && property(&summary, "APPLICATION_ID")? == package
            && property(&summary, "SIGNER_SHA256")?.eq_ignore_ascii_case(&pin)
            && property(&summary, "APK_SHA256")?.eq_ignore_ascii_case(&sha256),
        "Перепроверка сведений APK не пройдена",
    )?;
    let manifest = Manifest {
        schema_version: 1,
        channel: "stable".into(),
        tag: release.tag.clone(),
        version_name: release.version.clone(),
        version_code: release.code,
        application_id: package.into(),
        min_sdk,
        abi: ABI.into(),
        apk_name: apk_name(&release.tag),
        size_bytes: metadata.len(),
        sha256,
        signer_sha256: pin.clone(),
        commit: commit.into(),
        notes_ru: release.notes.clone(),
    };
    let expected = Context {
        installed_code: 0,
        device_api: min_sdk,
        device_abis: vec![ABI.into()],
        expected_tag: release.tag.clone(),
        asset_name: apk_name(&release.tag),
        asset_size: metadata.len(),
        pinned_signer_sha256: pin,
    };
    require(
        manifest.decide(package, &expected) == Decision::OfferDownload,
        "Отказ клиента обновлений",
    )?;
    Ok(manifest)
}

fn empty(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    require(
        !fs::symlink_metadata(dir)?.is_symlink() && fs::read_dir(dir)?.next().is_none(),
        "Для комплекта нужен пустой каталог",
    )
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn copy(apk: &Path, to: &Path, manifest: &Manifest) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(to)?;
    let written = io::copy(&mut File::open(apk)?, &mut file)?;
    file.sync_all()?;
    require(
        written == manifest.size_bytes && hash(to)? == manifest.sha256,
        "APK изменился при копировании",
    )
}

pub(crate) fn checksum(m: &Manifest) -> String {
    format!("{}  {}\n", m.sha256, m.apk_name)
}

pub(crate) fn pack(release: &Release, commit: &str, apk: &Path, dir: &Path) -> Result<()> {
    let manifest = from_apk(release, commit, apk, false)?;
    empty(dir)?;
    copy(apk, &dir.join(&manifest.apk_name), &manifest)?;
    write(
        &dir.join(format!("{}.sha256", manifest.apk_name)),
        checksum(&manifest).as_bytes(),
    )?;
    write(
        &dir.join("release.json"),
        &serde_json::to_vec_pretty(&manifest)?,
    )?;
    verify(release, commit, dir)?;
    println!("Готов комплект {} в {}", release.tag, dir.display());
    Ok(())
}

pub(crate) fn verify(release: &Release, commit: &str, dir: &Path) -> Result<Manifest> {
    let names: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    require(
        names.len() == 3
            && names
                .iter()
                .all(|f| f.file_type().is_ok_and(|t| t.is_file())),
        "Нужны только три обычных файла выпуска",
    )?;
    let manifest = from_apk(release, commit, &dir.join(apk_name(&release.tag)), false)?;
    let json = fs::read(dir.join("release.json"))?;
    let actual = Manifest::parse(&json, STABLE_PACKAGE).map_err(|_| "Недопустимый release.json")?;
    require(
        actual == manifest && json == serde_json::to_vec_pretty(&manifest)?,
        "Описание выпуска не соответствует APK или исходникам",
    )?;
    let sidecar = fs::read_to_string(dir.join(format!("{}.sha256", manifest.apk_name)))?;
    require(sidecar == checksum(&manifest), "Не совпадает .sha256")?;
    Ok(manifest)
}

/// Отдельная статическая лента. Ни один из её ответов не является вложением публичного выпуска.
pub(crate) fn e2e(apk: &Path, dir: &Path) -> Result<()> {
    let release = Release {
        tag: "v0.1.1".into(),
        version: "0.1.1".into(),
        code: 2,
        notes: vec![
            "Добавили вторую трассу с лавой.".into(),
            "Теперь можно выбрать удобную сторону для управления.".into(),
        ],
    };
    // Пустая история допустима лишь в локальной фикстуре до первого коммита.
    let commit = head().unwrap_or_else(|_| "0".repeat(40));
    let manifest = from_apk(&release, &commit, apk, true)?;
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    let latest = json!({
        "id":900,"tag_name":release.tag,"published_at":"2026-12-27T11:00:00Z","draft":false,"prerelease":false,
        "assets":[
            {"id":12,"state":"uploaded","name":"release.json","size":bytes.len(),
                "digest":format!("sha256:{:x}",Sha256::digest(&bytes))},
            {"id":18,"state":"uploaded","name":manifest.apk_name,"size":manifest.size_bytes,
                "digest":format!("sha256:{}",manifest.sha256)}
        ]
    });
    empty(dir)?;
    let base = dir.join("repos/yavasilek/na-vylet/releases");
    fs::create_dir_all(base.join("assets"))?;
    copy(apk, &base.join("assets/18"), &manifest)?;
    write(&base.join("assets/12"), &bytes)?;
    write(&base.join("latest"), &serde_json::to_vec_pretty(&latest)?)?;
    println!("Лента только для пакета {TEST_PACKAGE} в {}", dir.display());
    Ok(())
}
