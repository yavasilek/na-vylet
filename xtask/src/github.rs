use super::{Release, Result, bundle, head, output, require};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use updater::{ABI, Context, Decision, Manifest, STABLE_PACKAGE, apk_name, lower_hex, valid_tag};

const REPO: &str = "yavasilek/na-vylet";
const OWNER: &str = "yavasilek";
const GATE: &str = r".local\share\prepublish\toolsrc\prepublish.ps1";

#[path = "ci.rs"]
pub(crate) mod ci;

fn api(endpoint: &str, extra: &[&str]) -> Result<String> {
    let path = format!("repos/{REPO}/{endpoint}");
    let mut args = vec![
        "api",
        "--hostname",
        "github.com",
        "-H",
        "X-GitHub-Api-Version: 2026-03-10",
        &path,
    ];
    args.extend_from_slice(extra);
    output("gh", &args)
}

pub(crate) fn local_tag(release: &Release) -> Result<String> {
    require(
        output("git", &["status", "--porcelain", "--untracked-files=all"])?.is_empty(),
        "Нужно чистое дерево точного выпуска",
    )?;
    let commit = head()?;
    let tag = &release.tag;
    if let Ok(tag_ref) = std::env::var("GITHUB_REF") {
        require(
            tag_ref == format!("refs/tags/{tag}"),
            "Версия не совпадает с ref запуска",
        )?;
    }
    let resolved = output(
        "git",
        &[
            "rev-parse",
            "--verify",
            &format!("refs/tags/{tag}^{{commit}}"),
        ],
    )?;
    require(resolved == commit, "Локальный тег не указывает на HEAD")?;
    Ok(commit)
}

fn check_tag(release: &Release, commit: &str) -> Result<()> {
    let tag = &release.tag;
    require(local_tag(release)? == commit, "Изменился локальный тег")?;
    let remote: Value = serde_json::from_str(&api(&format!("git/ref/tags/{tag}"), &[])?)?;
    let sha = remote["object"]["sha"]
        .as_str()
        .ok_or("Нет объекта тега в GitHub")?;
    require(
        lower_hex(sha, 40) && remote["ref"] == format!("refs/tags/{tag}"),
        "Не удалось проверить тег GitHub",
    )?;
    let tag_sha = match remote["object"]["type"].as_str() {
        Some("commit") => sha.to_string(),
        Some("tag") => api(&format!("git/tags/{sha}"), &["--jq", ".object.sha"])?,
        _ => return Err("Неизвестный тип тега".into()),
    };
    require(tag_sha == commit, "Удалённый тег не совпадает с HEAD")?;
    let main = api("commits/main", &["--jq", ".sha"])?;
    require(lower_hex(&main, 40), "Неизвестный SHA ветки main")?;
    output("git", &["merge-base", "--is-ancestor", commit, &main])
        .map_err(|_| "Коммит вне истории main или история загружена не полностью")?;
    Ok(())
}

fn published_asset<'a>(item: &'a Value, name: &str) -> Result<&'a Value> {
    let mut matches = item["assets"]
        .as_array()
        .ok_or("Некорректный список вложений")?
        .iter()
        .filter(|a| a["name"] == name);
    let asset = matches
        .next()
        .ok_or_else(|| format!("В выпуске отсутствует {name}"))?;
    require(
        matches.next().is_none()
            && asset["state"] == "uploaded"
            && asset["id"].as_u64().is_some_and(|v| v > 0)
            && asset["size"].as_u64().is_some_and(|v| v > 0),
        "Дубликат или незавершённая загрузка вложения",
    )?;
    Ok(asset)
}

fn releases() -> Result<Vec<Value>> {
    let raw = api("releases?per_page=100", &["--paginate", "--slurp"])?;
    let pages: Vec<Vec<Value>> = serde_json::from_str(&raw)?;
    require(!pages.is_empty(), "GitHub не подтвердил историю выпусков")?;
    Ok(pages.into_iter().flatten().collect())
}

fn code_allowed(next: u64, previous: &[u64]) -> bool {
    previous.iter().all(|v| *v < next)
        && previous.iter().collect::<HashSet<_>>().len() == previous.len()
}

fn check_history(release: &Release, all: &[Value], draft: Option<u64>) -> Result<()> {
    // До любых сетевых обращений за историческими манифестами. Разрешён только
    // собственный черновик текущей операции, независимо от результата CI.
    for item in all.iter().filter(|r| r["tag_name"] == release.tag) {
        require(
            item["draft"] == true && draft.is_some() && item["id"].as_u64() == draft,
            "Этот тег уже занят",
        )?;
    }
    let pin = bundle::signer(false)?;
    let mut codes = Vec::new();
    for item in all {
        let tag = item["tag_name"]
            .as_str()
            .ok_or("Нет тега в истории выпусков")?;
        let is_draft = item["draft"]
            .as_bool()
            .ok_or("Неизвестное состояние выпуска")?;
        if is_draft
            || item["prerelease"]
                .as_bool()
                .ok_or("Неизвестный канал выпуска")?
        {
            continue;
        }
        require(valid_tag(tag), "Неизвестный формат старого тега")?;
        let json = published_asset(item, "release.json")?;
        let apk = published_asset(item, &apk_name(tag))?;
        require(
            json["size"].as_u64().unwrap() <= updater::MAX_MANIFEST,
            "Слишком большой release.json",
        )?;
        let text = api(
            &format!("releases/assets/{}", json["id"]),
            &["-H", "Accept: application/octet-stream"],
        )?;
        let manifest = Manifest::parse(text.as_bytes(), STABLE_PACKAGE)
            .map_err(|_| "Невозможно проверить код старого выпуска")?;
        let ctx = Context {
            installed_code: 0,
            device_api: 1000,
            device_abis: vec![ABI.into()],
            expected_tag: tag.into(),
            asset_name: apk_name(tag),
            asset_size: apk["size"].as_u64().unwrap(),
            pinned_signer_sha256: pin.clone(),
        };
        require(
            manifest.decide(STABLE_PACKAGE, &ctx) == Decision::OfferDownload,
            "Неполный или некорректный предыдущий выпуск",
        )?;
        codes.push(manifest.version_code);
    }
    require(
        code_allowed(release.code, &codes),
        "versionCode обязан строго возрастать без повторов",
    )
}

fn source(release: &Release) -> Result<String> {
    require(
        output("git", &["status", "--porcelain", "--untracked-files=all"])?.is_empty(),
        "Нужно чистое дерево точного выпуска",
    )?;
    let origin = output("git", &["remote", "get-url", "origin"])?;
    let url = origin
        .trim_end_matches('/')
        .strip_suffix(".git")
        .unwrap_or_else(|| origin.trim_end_matches('/'));
    require(
        url == format!("https://github.com/{REPO}") || url == format!("git@github.com:{REPO}"),
        "Неожиданный origin",
    )?;
    let repo: Value = serde_json::from_str(&output(
        "gh",
        &["api", "--hostname", "github.com", &format!("repos/{REPO}")],
    )?)?;
    require(
        repo["full_name"] == REPO && repo["visibility"] == "public" && repo["fork"] == false,
        "Требуется публичный репозиторий владельца",
    )?;
    let commit = head()?;
    check_tag(release, &commit)?;
    Ok(commit)
}

pub(crate) fn preflight(release: &Release) -> Result<String> {
    let commit = source(release)?;
    history(release)?;
    Ok(commit)
}

pub(crate) fn history(release: &Release) -> Result<()> {
    check_history(release, &releases()?, None)
}

/// Только эта функция передаёт GitHub команду записи. Профиль исполняется
/// самим локальным инструментом владельца. При отсутствии профиля запуск запрещён.
fn gated_gh(args: &[&str]) -> Result<()> {
    let gate = PathBuf::from(
        std::env::var_os("USERPROFILE").ok_or("Недоступен домашний каталог Windows")?,
    )
    .join(GATE);
    require(
        cfg!(windows) && gate.is_file(),
        "Недоступен обязательный локальный профиль публикации",
    )?;
    // The owner's outer `prepublish publish` has verified this revision and signed
    // candidate. Revalidate its receipt, including policy and age, before each write.
    if std::env::var("PREPUBLISH_ACTIVE").as_deref() == Ok("1") {
        let gate_dir = gate.parent().ok_or("Нет каталога проверок")?;
        let registry: Value = serde_json::from_slice(&fs::read(gate_dir.join("projects.json"))?)?;
        let root = registry["projects"]["na-vylet"]["path"]
            .as_str()
            .ok_or("Неизвестный профиль публикации")?;
        require(
            fs::canonicalize(root)? == fs::canonicalize(".")?,
            "Проверена другая рабочая папка",
        )?;
        let valid = Command::new("pwsh")
            .args([
                "-NoProfile",
                "-File",
                path_text(&gate)?,
                "ensure",
                "na-vylet",
            ])
            .status()?;
        require(valid.success(), "Требуется полная проверка публикации")?;
        let receipt: Value = serde_json::from_slice(&fs::read(
            gate_dir
                .parent()
                .ok_or("Нет каталога отчётов")?
                .join("results/na-vylet/last-pass.json"),
        )?)?;
        require(
            receipt["status"] == "passed"
                && receipt["publication_ready"] == true
                && receipt["clean"] == true
                && receipt["commit"] == head()?,
            "Нет допуска для текущей ревизии",
        )?;
        let result = Command::new("gh").args(args).status()?;
        return require(result.success(), "GitHub не подтвердил запись");
    }
    let status = Command::new("pwsh")
        .args([
            "-NoProfile",
            "-File",
            path_text(&gate)?,
            "publish",
            "na-vylet",
            "--",
            "gh",
        ])
        .args(args)
        .status()?;
    require(
        status.success(),
        "Публикация не подтверждена локальным профилем или GitHub",
    )
}

fn path_text(path: &Path) -> Result<&str> {
    path.to_str().ok_or_else(|| "Нужен путь UTF-8".into())
}

struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn verify_draft(item: &Value, dir: &Path, manifest: &Manifest, download: &Path) -> Result<()> {
    require(
        item["draft"] == true
            && item["prerelease"] == false
            && item["tag_name"] == manifest.tag
            && item["assets"]
                .as_array()
                .is_some_and(|assets| assets.len() == 3),
        "Черновик заполнен не полностью",
    )?;
    fs::create_dir(download)?;
    for file in [
        &manifest.apk_name[..],
        &format!("{}.sha256", manifest.apk_name),
        "release.json",
    ] {
        let asset = published_asset(item, file)?;
        let src = dir.join(file);
        let dest = download.join(file);
        require(
            asset["size"] == src.metadata()?.len(),
            "Не совпадает размер вложения",
        )?;
        let out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)?;
        let status = Command::new("gh")
            .args([
                "api",
                "--hostname",
                "github.com",
                "-H",
                "Accept: application/octet-stream",
                "-H",
                "X-GitHub-Api-Version: 2026-03-10",
                &format!("repos/{REPO}/releases/assets/{}", asset["id"]),
            ])
            .stdout(out)
            .status()?;
        require(status.success(), "Не удалось повторно получить вложение")?;
        require(
            bundle::hash(&src)? == bundle::hash(&dest)?,
            "Не совпадают байты черновика",
        )?;
    }
    Ok(())
}

pub(crate) fn publish(release: &Release, dir: &Path) -> Result<()> {
    require(
        cfg!(windows) && std::env::var_os("GITHUB_ACTIONS").is_none(),
        "Публикация доступна владельцу с проверенного ПК",
    )?;
    require(
        output(
            "gh",
            &["api", "--hostname", "github.com", "user", "--jq", ".login"],
        )? == OWNER,
        "Сначала войдите как владелец проекта",
    )?;
    let lock_path = PathBuf::from(output(
        "git",
        &["rev-parse", "--git-path", "navylet-release.lock"],
    )?);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)?;
    let _lock = Lock(lock_path);
    let commit = preflight(release)?;
    let manifest = bundle::verify(release, &commit, dir)?;
    let apk = dir.join(&manifest.apk_name);
    let sha = dir.join(format!("{}.sha256", manifest.apk_name));
    let json = dir.join("release.json");
    // Хранение временных файлов вне checkout исключает влияние на чистоту дерева.
    let work = std::env::temp_dir().join(format!(
        "navylet-{}-{}-{}",
        release.tag,
        std::process::id(),
        std::time::UNIX_EPOCH.elapsed()?.as_micros()
    ));
    fs::create_dir(&work)?;
    let notes = work.join("notes.txt");
    fs::write(&notes, release.notes.join("\n"))?;
    gated_gh(&[
        "release",
        "create",
        &release.tag,
        "--repo",
        "github.com/yavasilek/na-vylet",
        "--verify-tag",
        "--draft",
        "--title",
        &format!("На вылет {}", release.version),
        "--notes-file",
        path_text(&notes)?,
        path_text(&apk)?,
        path_text(&sha)?,
        path_text(&json)?,
    ])?;
    let history = releases()?;
    let mut matching = history.iter().filter(|r| r["tag_name"] == release.tag);
    let draft = matching.next().ok_or("Не удалось прочитать черновик")?;
    let id = draft["id"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("В GitHub отсутствует ID черновика")?;
    require(matching.next().is_none(), "Дубликат черновика")?;
    check_history(release, &history, Some(id))?;
    require(
        source(release)? == commit && bundle::verify(release, &commit, dir)? == manifest,
        "После создания черновика изменились входные данные",
    )?;
    verify_draft(draft, dir, &manifest, &work.join("download"))?;
    gated_gh(&[
        "api",
        "--hostname",
        "github.com",
        "-X",
        "PATCH",
        &format!("repos/{REPO}/releases/{id}"),
        "-F",
        "draft=false",
        "-F",
        "prerelease=false",
        "-f",
        "make_latest=true",
        "--silent",
    ])?;
    println!(
        "Проверяем опубликованный выпуск https://github.com/{REPO}/releases/tag/{}",
        release.tag
    );
    // The anonymous latest endpoint can still point at the previous tag
    // immediately after PATCH. Let the public view settle, then enforce
    // the same complete manifest, APK and checksum checks.
    std::thread::sleep(std::time::Duration::from_secs(10));
    updater::verify_published(&manifest)?;
    println!(
        "Анонимно проверены latest и вложения. Копия сверки хранится в {}",
        work.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_must_be_strictly_older() {
        assert!(code_allowed(1, &[]));
        assert!(code_allowed(4, &[3, 1, 2]));
        assert!(!code_allowed(2, &[2, 1]));
        assert!(!code_allowed(4, &[3, 1, 3]));
        assert!(!code_allowed(5, &[1, 6]));
    }

    #[test]
    fn publication_paths_never_accept_a_published_tag_or_another_draft() {
        let release = Release::parse(
            "VERSION_NAME=1.0.2\nVERSION_CODE=7",
            "## 1.0.2\n- Исправления",
        )
        .unwrap();
        for (draft, expected) in [
            (false, None),
            (false, Some(12)),
            (true, None),
            (true, Some(13)),
        ] {
            let all =
                [serde_json::json!({"tag_name":"v1.0.2","id":12,"draft":draft,"prerelease":false})];
            assert_eq!(
                check_history(&release, &all, expected)
                    .unwrap_err()
                    .to_string(),
                "Этот тег уже занят"
            );
        }
    }
    #[test]
    fn incomplete_or_ambiguous_assets_rejected() {
        let data = serde_json::json!({"assets":[{"id":1,"name":"release.json","size":1,"state":"uploaded"}]});
        assert!(published_asset(&data, "release.json").is_ok());
        assert!(published_asset(&data, "a.apk").is_err());
        let duplicates = serde_json::json!({"assets":[data["assets"][0],data["assets"][0]]});
        assert!(published_asset(&duplicates, "release.json").is_err());
    }
}
