mod bundle;
mod github;

use serde_json::Value;
use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use updater::{ABI, MAX_CODE, Manifest, STABLE_PACKAGE, lower_hex, valid_version};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn require(ok: bool, error: &str) -> Result<()> {
    if !ok {
        return Err(error.into());
    }
    Ok(())
}

fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        // Параметры сборки и ответы API не дублируем в журнале.
        return Err(format!("{program} завершился с ошибкой {}", out.status).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn property<'a>(text: &'a str, key: &str) -> Result<&'a str> {
    let mut values = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(k, _)| *k == key);
    let (_, value) = values.next().ok_or_else(|| format!("Нет поля {key}"))?;
    require(values.next().is_none(), "Повторное поле")?;
    Ok(value)
}

#[derive(Debug, PartialEq, Eq)]
struct Release {
    version: String,
    code: u64,
    tag: String,
    notes: Vec<String>,
}

impl Release {
    fn parse(props: &str, changelog: &str) -> Result<Self> {
        let version = property(props, "VERSION_NAME")?.to_owned();
        let raw_code = property(props, "VERSION_CODE")?;
        let code = raw_code.parse::<u64>()?;
        require(
            valid_version(&version)
                && code.to_string() == raw_code
                && (1..=MAX_CODE).contains(&code),
            "Неверная версия или код",
        )?;
        let title = format!("## {version}");
        let bracket = format!("## [{version}]");
        let is_target = |s: &str| s.trim_end() == title || s.trim_end() == bracket;
        require(
            changelog.lines().filter(|s| is_target(s)).count() == 1,
            "Нужен один раздел CHANGELOG для этой версии",
        )?;
        let notes: Vec<_> = changelog
            .lines()
            .skip_while(|s| !is_target(s))
            .skip(1)
            .take_while(|s| !s.starts_with("## "))
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.strip_prefix("- ").unwrap_or_default().trim().to_owned())
            .collect();
        require(
            (1..=5).contains(&notes.len())
                && notes.iter().all(|s| {
                    (1..=180).contains(&s.chars().count()) && !s.chars().any(char::is_control)
                }),
            "Нужно от одной до пяти коротких строк изменений",
        )?;
        Ok(Self {
            tag: format!("v{version}"),
            version,
            code,
            notes,
        })
    }

    fn local() -> Result<Self> {
        let props = fs::read_to_string("version.properties")?;
        let notes = fs::read_to_string("CHANGELOG.md")?;
        let release = Self::parse(&props, &notes)?;
        let schema: Value = serde_json::from_slice(&fs::read("update/release.schema.json")?)?;
        let example = fs::read("update/fixtures/release.example.json")?;
        let parsed = Manifest::parse(&example, STABLE_PACKAGE)
            .map_err(|_| "Неверная фикстура release.json")?;
        let keys = serde_json::to_value(&parsed)?;
        let props = schema["properties"].as_object().ok_or("Нет полей схемы")?;
        let required = schema["required"]
            .as_array()
            .ok_or("Нет обязательных полей")?;
        let fields = keys.as_object().ok_or("Пример должен быть объектом")?;
        require(
            schema["additionalProperties"] == false
                && schema["type"] == "object"
                && props.len() == fields.len()
                && fields.len() == required.len()
                && fields
                    .keys()
                    .all(|k| props.contains_key(k) && required.iter().any(|v| v == k))
                && props["schemaVersion"]["const"] == 1
                && props["channel"]["const"] == "stable"
                && props["abi"]["const"] == ABI
                && props["applicationId"]["const"] == STABLE_PACKAGE
                && props["versionCode"]["maximum"] == MAX_CODE
                && props["sizeBytes"]["maximum"] == updater::MAX_APK,
            "Обнаружено расхождение схемы выпуска",
        )?;
        let cases: Value = serde_json::from_slice(&fs::read("update/fixtures/cases.json")?)?;
        require(
            cases["cases"].as_array().is_some_and(|c| c.len() == 19),
            "Нужны 19 случаев проверки",
        )?;
        let gradle = fs::read_to_string("android/app/build.gradle")?;
        for reference in [
            "../version.properties",
            "version.VERSION_NAME",
            "version.VERSION_CODE",
            STABLE_PACKAGE,
            ABI,
        ] {
            require(
                gradle.contains(reference),
                "Gradle расходится с источником версии",
            )?;
        }
        Ok(release)
    }
}

fn head() -> Result<String> {
    let id = output("git", &["rev-parse", "--verify", "HEAD"])?;
    require(lower_hex(&id, 40), "Ожидается полный SHA коммита")?;
    Ok(id)
}

fn run(args: &[String]) -> Result<()> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if let ["e2e-bundle", apk, dir] = args.as_slice() {
        return bundle::e2e(Path::new(apk), Path::new(dir));
    }
    let release = Release::local()?;
    println!("На вылет {} · код {}", release.tag, release.code);
    match args.as_slice() {
        ["config"] => Ok(()),
        ["ci-release-check"] => github::ci::check(&release),
        ["history-check"] => github::history(&release),
        ["candidate",apk,dir] => {
            let commit = github::local_tag(&release)?;
            bundle::pack(&release, &commit, Path::new(apk), Path::new(dir))
        }
        ["release-check"] => github::preflight(&release).map(|_|()),
        ["release-pack",apk,dir] => {
            let commit=github::preflight(&release)?;
            bundle::pack(&release, &commit,Path::new(apk),Path::new(dir))
        }
        ["release-verify",dir] => {
            let commit=github::preflight(&release)?;
            bundle::verify(&release,&commit,Path::new(dir)).map(|_|())
        }
        ["publish",tag,dir] => {
            require(*tag==release.tag,"Нужно явно подтвердить точный тег")?;
            github::publish(&release,Path::new(dir))
        }
        ["smoke",dir] => {
            let manifest=bundle::verify(&release,&head()?,Path::new(dir))?;
            updater::verify_published(&manifest)?;
            Ok(())
        }
        _=>Err("cargo xtask config | ci-release-check | candidate APK КАТАЛОГ | history-check | e2e-bundle APK КАТАЛОГ | release-check | release-pack APK КАТАЛОГ | release-verify КАТАЛОГ | publish ТЕГ КАТАЛОГ | smoke КАТАЛОГ".into()),
    }
}

fn main() {
    if let Err(error) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("Проверка остановлена. {error}");
        std::process::exit(1);
    }
    println!("Готово");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_requires_exact_version_and_notes() {
        let notes = "## 0.1.1\n- Новая трасса\n## 0.1.0\n- Старт";
        for (version, code) in [
            ("0.1.1", "02"),
            ("0.1.1", "0"),
            ("0.1.0-beta", "2"),
            ("1.0.0", "2"),
            ("0.1.1", "2100000001"),
        ] {
            assert!(
                Release::parse(
                    &format!("VERSION_NAME={version}\nVERSION_CODE={code}"),
                    notes
                )
                .is_err()
            );
        }
        let props = "VERSION_NAME=0.1.1\nVERSION_CODE=2";
        let release = Release::parse(props, notes).unwrap();
        assert_eq!(release.notes, ["Новая трасса"]);
        assert!(Release::parse(props, &format!("{notes}\n{notes}")).is_err());
        assert!(Release::parse(props, "## 0.1.1").is_err());
    }
}
