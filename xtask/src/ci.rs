//! Только чтение. Эта ветка не используется для формирования комплекта или публикации.
use super::{
    REPO, Release, Result, bundle, check_history, published_asset, releases, require, source,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};
use updater::{ABI, Context, Decision, MAX_APK, MAX_MANIFEST, Manifest, STABLE_PACKAGE, apk_name};

#[derive(Debug, PartialEq, Eq)]
enum Current {
    Absent,
    Draft(u64),
    Published(u64),
}

fn current(release: &Release, all: &[Value]) -> Result<Current> {
    let mut matching = all.iter().filter(|r| r["tag_name"] == release.tag);
    let Some(item) = matching.next() else {
        return Ok(Current::Absent);
    };
    require(
        matching.next().is_none(),
        "Несколько выпусков с одним тегом",
    )?;
    let id = item["id"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or("Неверный ID выпуска")?;
    require(
        item["prerelease"] == false,
        "Тег занят предварительным выпуском",
    )?;
    if item["draft"] == true {
        return Ok(Current::Draft(id));
    }
    require(
        item["draft"] == false && item["published_at"].as_str().is_some_and(|v| !v.is_empty()),
        "Не подтверждена публикация",
    )?;
    Ok(Current::Published(id))
}

// Не сравнивать счётчики загрузок: они меняются и при нашей собственной проверке.
fn snapshot(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .map(|r| {
            let assets: Vec<_> = r["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| json!([a["id"], a["name"], a["state"], a["size"], a["digest"]]))
                .collect();
            json!([
                r["id"],
                r["tag_name"],
                r["draft"],
                r["prerelease"],
                r["published_at"],
                assets
            ])
        })
        .collect()
}

fn files<'a>(release: &Release, item: &'a Value) -> Result<[&'a Value; 3]> {
    require(
        item["assets"].as_array().is_some_and(|a| a.len() == 3),
        "Нужны ровно три вложения",
    )?;
    let apk = apk_name(&release.tag);
    let assets = [
        published_asset(item, "release.json")?,
        published_asset(item, &format!("{apk}.sha256"))?,
        published_asset(item, &apk)?,
    ];
    let mut ids = HashSet::new();
    for (a, max) in assets.iter().zip([MAX_MANIFEST, MAX_MANIFEST, MAX_APK]) {
        require(
            ids.insert(a["id"].as_u64().unwrap()) && a["size"].as_u64().unwrap() <= max,
            "Неуникальный ID или превышен лимит размера",
        )?;
    }
    Ok(assets)
}

fn validate_metadata(
    release: &Release,
    commit: &str,
    pin: &str,
    apk: &Value,
    bytes: &[u8],
) -> Result<Manifest> {
    let manifest = Manifest::parse(bytes, STABLE_PACKAGE).map_err(|_| "Неверный release.json")?;
    let ctx = Context {
        installed_code: 0,
        device_api: 1000,
        device_abis: vec![ABI.into()],
        expected_tag: release.tag.clone(),
        asset_name: apk_name(&release.tag),
        asset_size: apk["size"].as_u64().ok_or("Не указан размер APK")?,
        pinned_signer_sha256: pin.into(),
    };
    require(
        manifest.decide(STABLE_PACKAGE, &ctx) == Decision::OfferDownload
            && manifest.commit == commit
            && manifest.version_code == release.code
            && manifest.version_name == release.version
            && manifest.notes_ru == release.notes,
        "Опубликованный манифест не соответствует ревизии",
    )?;
    Ok(manifest)
}

fn fetch(asset: &Value, path: &Path) -> Result<String> {
    let size = asset["size"].as_u64().ok_or("Не указан размер")?;
    let id = asset["id"].as_u64().ok_or("Не указан ID")?;
    let mut out = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut child = Command::new("gh")
        .args([
            "api",
            "--method",
            "GET",
            "--hostname",
            "github.com",
            "-H",
            "Accept: application/octet-stream",
            "-H",
            "X-GitHub-Api-Version: 2026-03-10",
            &format!("repos/{REPO}/releases/assets/{id}"),
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    let input = child.stdout.take().ok_or("Нет ответа GitHub")?;
    let count = io::copy(&mut input.take(size + 1), &mut out);
    let status = child.wait()?;
    require(
        status.success() && count? == size,
        "Не удалось получить точные байты вложения",
    )?;
    drop(out);
    let sha = bundle::hash(path)?;
    require(
        asset["digest"].is_null() || asset["digest"] == format!("sha256:{sha}"),
        "Расхождение с контрольной суммой GitHub",
    )?;
    Ok(sha)
}

struct Scratch(PathBuf, String);
impl Drop for Scratch {
    fn drop(&mut self) {
        for name in ["release.json", &self.1, &format!("{}.sha256", self.1)] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn verify_existing(release: &Release, commit: &str, item: &Value) -> Result<()> {
    let [json, sidecar, apk] = files(release, item)?;
    let path = std::env::temp_dir().join(format!(
        "navylet-ci-{}-{}",
        std::process::id(),
        UNIX_EPOCH.elapsed()?.as_nanos()
    ));
    fs::create_dir(&path)?;
    let dir = Scratch(path, apk_name(&release.tag));
    let metadata = dir.0.join("release.json");
    fetch(json, &metadata)?;
    let manifest = validate_metadata(
        release,
        commit,
        &bundle::signer(false)?,
        apk,
        &fs::read(metadata)?,
    )?;
    let checksum = dir.0.join(format!("{}.sha256", manifest.apk_name));
    fetch(sidecar, &checksum)?;
    require(
        fs::read_to_string(checksum)? == bundle::checksum(&manifest),
        "Неверная сумма в .sha256",
    )?;
    require(
        fetch(apk, &dir.0.join(&manifest.apk_name))? == manifest.sha256,
        "Не совпадает SHA-256 APK",
    )?;
    // Тот же Test-Android.ps1, что перед выпуском, включая apksigner, ABI и данные игрового пакета.
    bundle::verify(release, commit, &dir.0)?;
    Ok(())
}

// Два согласованных чтения. Если публикация началась в середине проверки,
// проверить комплект с тем же ID заново. Не считать исчезнувший релиз новым кандидатом.
fn observe(last: &mut Option<u64>, current: &Current) -> Result<()> {
    match current {
        Current::Absent => require(last.is_none(), "Выпуск исчез во время проверки"),
        Current::Draft(id) | Current::Published(id) => {
            require(last.is_none_or(|v| v == *id), "Изменился ID выпуска")?;
            *last = Some(*id);
            Ok(())
        }
    }
}

pub(crate) fn check(release: &Release) -> Result<()> {
    let commit = source(release)?;
    let mut last = None;
    let mut all = releases()?;
    for _ in 0..6 {
        let state = current(release, &all)?;
        observe(&mut last, &state)?;
        if matches!(state, Current::Draft(_)) {
            std::thread::sleep(Duration::from_secs(5));
            all = releases()?;
            continue;
        }
        let initial = snapshot(&all);
        let (this, prior): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|r| r["tag_name"] == release.tag);
        check_history(release, &prior, None)?;
        if let Some(item) = this.first() {
            verify_existing(release, &commit, item)?;
        }
        require(
            source(release)? == commit,
            "Ревизия изменилась во время проверки",
        )?;
        all = releases()?;
        if snapshot(&all) == initial {
            println!("Ревизия {commit}, состояние тега {state:?}. Запись в GitHub не выполнялась.");
            return Ok(());
        }
    }
    Err("Не удалось подтвердить стабильное состояние выпуска".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Release, Value, Value) {
        let m: Value =
            serde_json::from_str(include_str!("../../update/fixtures/release.example.json"))
                .unwrap();
        let release = Release {
            tag: m["tag"].as_str().unwrap().into(),
            version: m["versionName"].as_str().unwrap().into(),
            code: m["versionCode"].as_u64().unwrap(),
            notes: serde_json::from_value(m["notesRu"].clone()).unwrap(),
        };
        let item = json!({"id":10,"draft":false,"prerelease":false,"published_at":"2026-01-01T00:00:00Z","tag_name":release.tag,
        "assets":[
            {"id":1,"name":"release.json","size":650,"state":"uploaded"},
            {"id":2,"name":format!("{}.sha256",m["apkName"].as_str().unwrap()),"size":100,"state":"uploaded"},
            {"id":3,"name":m["apkName"],"size":m["sizeBytes"],"state":"uploaded"}
        ]});
        (release, item, m)
    }

    #[test]
    fn observes_publication_without_accepting_a_replacement_or_disappearance() {
        let (r, mut item, _) = fixture();
        let mut seen = None;
        observe(&mut seen, &current(&r, &[]).unwrap()).unwrap();
        item["draft"] = json!(true);
        let draft = current(&r, std::slice::from_ref(&item)).unwrap();
        assert_eq!(draft, Current::Draft(10));
        observe(&mut seen, &draft).unwrap();
        item["draft"] = json!(false);
        let published = current(&r, std::slice::from_ref(&item)).unwrap();
        assert_eq!(published, Current::Published(10));
        observe(&mut seen, &published).unwrap();
        assert!(observe(&mut seen, &Current::Published(11)).is_err());
        assert!(observe(&mut seen, &Current::Absent).is_err());
        assert!(current(&r, &[item.clone(), item.clone()]).is_err());
        item["prerelease"] = json!(true);
        assert!(current(&r, &[item]).is_err());
    }

    #[test]
    fn requires_exact_commit_code_notes_size_and_signer() {
        let (r, item, m) = fixture();
        let validate = |v: &Value| {
            validate_metadata(
                &r,
                m["commit"].as_str().unwrap(),
                m["signerSha256"].as_str().unwrap(),
                &item["assets"][2],
                v.to_string().as_bytes(),
            )
        };
        assert!(validate(&m).is_ok());
        for (key, value) in [
            ("versionCode", json!(3)),
            ("notesRu", json!(["Другой текст"])),
            ("commit", json!("d".repeat(40))),
            ("signerSha256", json!("d".repeat(64))),
            ("sizeBytes", json!(128)),
            ("applicationId", json!("com.yavasilek.navylet.debug")),
        ] {
            let mut wrong = m.clone();
            wrong[key] = value;
            assert!(validate(&wrong).is_err(), "{key}");
        }
    }

    #[test]
    fn snapshot_tracks_ids_and_digests_but_ignores_downloads() {
        let (r, item, _) = fixture();
        assert!(files(&r, &item).is_ok());
        let original = snapshot(std::slice::from_ref(&item));
        let mut changed = item.clone();
        changed["assets"][2]["download_count"] = json!(1);
        assert_eq!(original, snapshot(std::slice::from_ref(&changed)));
        changed["assets"][2]["digest"] = json!("sha256:123");
        assert_ne!(original, snapshot(std::slice::from_ref(&changed)));
        changed["assets"][2]["id"] = json!(2);
        assert!(files(&r, &changed).is_err());
        changed["assets"].as_array_mut().unwrap().pop();
        assert!(files(&r, &changed).is_err());
    }
}
