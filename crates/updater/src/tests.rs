//! Фикстуры проверяют протокол. Здесь нет реальных пакетов, сети и сессий Android.
use super::*;
use crate::network::{Body, Clock, Reply, Selection, Transport};
use crate::service::{Service, State};
use crate::storage::{Store, TTL};
use reqwest::Request;
use reqwest::header::{HeaderMap, HeaderName};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;

const FIXTURE: &str = include_str!("../../../update/fixtures/release.example.json");
const PIN: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const APK: &[u8] = b"synthetic bytes, not an actual APK";
const ORIGIN: &str = "https://api.github.com";
const NOW: u64 = 1_798_368_000;

fn example() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn patch(raw: &mut Value, changes: &Value) {
    for (k, v) in changes.as_object().into_iter().flatten() {
        raw[k] = v.clone();
    }
}

#[test]
fn all_19_independent_manifest_cases() {
    let data: Value =
        serde_json::from_str(include_str!("../../../update/fixtures/cases.json")).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    for case in cases {
        let mut raw = example();
        let mut ctx = data["baseline"].clone();
        patch(&mut raw, &case["patch"]);
        patch(&mut ctx, &case["baselinePatch"]);
        let context: Context = serde_json::from_value(ctx).unwrap();
        let result = Manifest::parse(&serde_json::to_vec(&raw).unwrap(), STABLE_PACKAGE)
            .map(|m| m.decide(STABLE_PACKAGE, &context))
            .unwrap_or_else(|e| e);
        assert_eq!(json!(result), case["expected"], "case {}", case["id"]);
    }
}

#[test]
fn malformed_manifest_and_duplicate_fields() {
    for value in [
        json!({"versionCode":2.0}),
        json!({"sizeBytes":"50331648"}),
        json!({"schemaVersion":true}),
        json!({"apkName":"NaVylet-v1.01.0-arm64-v8a.apk"}),
        json!({"tag":"v0.1.1-rc1"}),
        json!({"tag":"v.0.1"}),
        json!({"versionName":"1.0.1.0"}),
        json!({"commit":"A".repeat(40)}),
        json!({"minSdk":25}),
        json!({"versionCode":MAX_CODE+1}),
        json!({"channel":"nightly"}),
        json!({"notesRu":[]}),
        json!({"notesRu":[""]}),
        json!({"notesRu":["a\nb"]}),
        json!({"notesRu":["а".repeat(181)]}),
        json!({"abi":"x86_64"}),
    ] {
        let mut data = example();
        patch(&mut data, &value);
        assert_eq!(
            Manifest::parse(data.to_string().as_bytes(), STABLE_PACKAGE),
            Err(Decision::InvalidSchema),
            "{value}"
        );
    }
    let duplicate = FIXTURE.replacen('{', "{\"versionCode\":3,", 1);
    assert!(Manifest::parse(duplicate.as_bytes(), STABLE_PACKAGE).is_err());
    let invalid_utf8 = FIXTURE
        .replace("Добавили", "bad")
        .into_bytes()
        .into_iter()
        .map(|v| if v == b'b' { 255 } else { v })
        .collect::<Vec<_>>();
    assert!(Manifest::parse(&invalid_utf8, STABLE_PACKAGE).is_err());
    assert!(Manifest::parse(FIXTURE.as_bytes(), "com.yavasilek.navylet.e2e").is_err());
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn metadata() -> Vec<u8> {
    let mut data = example();
    data["sha256"] = json!(sha(APK));
    data["sizeBytes"] = json!(APK.len());
    serde_json::to_vec(&data).unwrap()
}

fn latest() -> Value {
    json!({
        "id":900,"published_at":"2026-12-27T11:00:00Z","tag_name":"v0.1.1","draft":false,
        "prerelease":false,"future_field":true,"assets":[
            {"id":12,"name":"release.json","size":metadata().len(),"state":"uploaded"},
            {"id":18,"name":"NaVylet-v0.1.1-arm64-v8a.apk","size":APK.len(),"state":"uploaded",
             "digest":format!("sha256:{}",sha(APK)), "browser_download_url":"https://ignored.invalid/file"},
            {"id":50,"name":"other.apk","size":20,"state":"uploaded"}
        ]
    })
}

#[test]
fn selects_exact_assets_only_for_complete_stable_release() {
    let valid = latest();
    let parse = |v: &Value| Selection::parse(v.to_string().as_bytes());
    let selected = parse(&valid).unwrap();
    assert_eq!(
        (selected.id, selected.manifest.id, selected.apk.id),
        (900, 12, 18)
    );
    for changes in [
        json!({"draft":true}),
        json!({"prerelease":true}),
        json!({"tag_name":"v0.1.1-beta"}),
        json!({"published_at":null}),
        json!({"assets":[]}),
        json!({"assets":[valid["assets"][0]]}),
        json!({"assets":[valid["assets"][0],valid["assets"][1],valid["assets"][0]]}),
        json!({"assets":[valid["assets"][0],valid["assets"][1],valid["assets"][1]]}),
    ] {
        let mut data = valid.clone();
        patch(&mut data, &changes);
        assert!(parse(&data).is_err(), "{changes}");
    }
    for field in [
        json!({"id":0}),
        json!({"state":"new"}),
        json!({"size":0}),
        json!({"digest":"sha256:?"}),
    ] {
        let mut data = valid.clone();
        patch(&mut data["assets"][1], &field);
        assert!(parse(&data).is_err());
    }
    assert!(Selection::parse(b"{").is_err());
}

#[derive(Default)]
struct FakeHttp {
    replies: Mutex<VecDeque<Result<Reply, String>>>,
    requests: Mutex<Vec<Request>>,
}

impl FakeHttp {
    fn enqueue(&self, reply: Reply) {
        self.replies.lock().unwrap().push_back(Ok(reply));
    }
    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
    fn standard(&self) {
        self.enqueue(reply(200, &[("etag", "\"v2\"")], latest().to_string()));
        self.enqueue(reply(200, &[], metadata()));
    }
}

impl Transport for FakeHttp {
    fn execute(&self, req: Request) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + '_>> {
        self.requests.lock().unwrap().push(req);
        Box::pin(async move {
            self.replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("неожиданный запрос")
        })
    }
}

fn reply(status: u16, headers: &[(&str, &str)], data: impl AsRef<[u8]>) -> Reply {
    let mut h = HeaderMap::new();
    for (name, value) in headers {
        h.insert(name.parse::<HeaderName>().unwrap(), value.parse().unwrap());
    }
    Reply {
        status,
        headers: h,
        body: Body::Fake([Ok(data.as_ref().to_vec())].into()),
    }
}

struct Phone {
    device: Mutex<Device>,
    apk: Mutex<Package>,
    permission: AtomicBool,
    settings: AtomicU64,
    checks: AtomicU64,
    installs: AtomicU64,
    copy_error: AtomicBool,
    status: Mutex<InstallStatus>,
    now: AtomicU64,
    notifications: Mutex<Vec<(u64, u64, u64)>>,
}

impl Platform for Phone {
    fn download_progress(&self, id: u64, done: u64, total: u64) {
        self.notifications.lock().unwrap().push((id, done, total));
    }
    fn download_finished(&self, id: u64) {
        self.notifications.lock().unwrap().push((id, 0, 0));
    }
    fn device(&self) -> Result<Device, String> {
        Ok(self.device.lock().unwrap().clone())
    }
    fn inspect(&self, path: &Path) -> Result<Package, String> {
        assert_eq!(fs::read(path).unwrap(), APK);
        Ok(self.apk.lock().unwrap().clone())
    }
    fn can_install(&self) -> Result<bool, String> {
        self.checks.fetch_add(1, Relaxed);
        Ok(self.permission.load(Relaxed))
    }
    fn settings(&self) -> Result<(), String> {
        self.settings.fetch_add(1, Relaxed);
        Ok(())
    }
    fn install(&self, path: &Path, m: &Manifest, op: u64) -> Result<(), String> {
        assert!(op > 0 && self.permission.load(Relaxed));
        assert_eq!(sha(&fs::read(path).unwrap()), m.sha256);
        if self.copy_error.load(Relaxed) {
            return Err(network::INVALID.into());
        }
        self.installs.fetch_add(1, Relaxed);
        *self.status.lock().unwrap() = InstallStatus::Pending;
        Ok(())
    }
    fn status(&self) -> Result<InstallStatus, String> {
        let mut status = self.status.lock().unwrap();
        if *status == InstallStatus::Pending {
            Ok(InstallStatus::Pending)
        } else {
            Ok(std::mem::replace(&mut *status, InstallStatus::None))
        }
    }
}

impl Clock for Phone {
    fn now(&self) -> u64 {
        self.now.load(Relaxed)
    }
}

struct Rig {
    _root: TempDir,
    phone: Arc<Phone>,
    http: Arc<FakeHttp>,
}

impl Rig {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let installed = Package {
            package: STABLE_PACKAGE.into(),
            version_name: "0.1.0".into(),
            version_code: 1,
            min_sdk: 26,
            debuggable: false,
            signers: vec![PIN.into()],
            has_library: true,
        };
        let phone = Phone {
            apk: Mutex::new(Package {
                version_code: 2,
                version_name: "0.1.1".into(),
                ..installed.clone()
            }),
            device: Mutex::new(Device {
                installed,
                api: 35,
                abis: vec![ABI.into()],
                free_bytes: 200_000_000,
                cache_dir: root.path().join("cache"),
                files_dir: root.path().join("data"),
            }),
            permission: AtomicBool::new(false),
            settings: AtomicU64::new(0),
            checks: AtomicU64::new(0),
            installs: AtomicU64::new(0),
            copy_error: AtomicBool::new(false),
            status: Mutex::new(InstallStatus::None),
            now: AtomicU64::new(NOW),
            notifications: Mutex::default(),
        };
        Rig {
            _root: root,
            phone: Arc::new(phone),
            http: Arc::new(FakeHttp::default()),
        }
    }
    fn updater(&self) -> Updater {
        let mut svc = Service::new(self.phone.clone());
        svc.transport = self.http.clone();
        svc.clock = self.phone.clone();
        svc.pin = PIN;
        svc.origin = ORIGIN;
        svc.disabled = false;
        svc.package = STABLE_PACKAGE;
        let mut u = Updater::with_service(svc);
        settle(&mut u);
        u
    }

    fn offered(&self) -> Updater {
        let mut u = self.updater();
        self.http.standard();
        act(&mut u, Action::Check);
        assert!(matches!(u.state, State::Offer(_)), "{:?}", u.state);
        u
    }

    fn ready(&self) -> Updater {
        let mut u = self.offered();
        self.http.enqueue(reply(200, &[], APK));
        act(&mut u, Action::Download);
        assert!(matches!(u.state, State::Ready(_)), "{:?}", u.state);
        u
    }

    fn payloads(&self) -> Vec<PathBuf> {
        let dir = self
            .phone
            .device()
            .unwrap()
            .cache_dir
            .join("navylet-payload");
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }
}

fn spin(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "задержка фоновой операции"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn settle(u: &mut Updater) {
    spin(|| {
        u.poll();
        !matches!(
            u.state,
            State::Checking | State::Downloading(..) | State::Verifying
        )
    });
}

fn act(u: &mut Updater, action: Action) {
    u.act(action);
    settle(u);
}

#[test]
fn no_traffic_before_explicit_check_no_download_when_deferred() {
    let rig = Rig::new();
    let mut u = rig.updater();
    u.enter();
    settle(&mut u);
    u.resume();
    assert_eq!(rig.http.count(), 0);
    assert_eq!(rig.phone.checks.load(Relaxed), 0);
    rig.http.standard();
    u.act(Action::Check);
    u.act(Action::Check);
    settle(&mut u);
    assert!(u.view().title.contains("0.1.1"));
    act(&mut u, Action::Later);
    assert!(matches!(u.state, State::Idle));
    assert_eq!(rig.http.count(), 2);
    assert!(rig.payloads().is_empty());
    let requests = rig.http.requests.lock().unwrap();
    assert_eq!(requests[0].headers()["user-agent"], "NaVylet-Android/0.1.0");
    assert_eq!(requests[0].headers()["x-github-api-version"], "2026-03-10");
    assert_eq!(
        requests[0].headers()["accept"],
        "application/vnd.github+json"
    );
    assert_eq!(requests[1].headers()["accept"], "application/octet-stream");
    assert!(requests[0].url().path().ends_with("/latest"));
    assert!(requests[1].url().path().ends_with("/assets/12"));
    for request in requests.iter() {
        assert!(!request.headers().contains_key("authorization"));
        assert!(!request.headers().contains_key("cookie"));
    }
}

#[test]
fn etag_and_integrity_checked_cache_across_restarts() {
    let rig = Rig::new();
    drop(rig.offered());
    let mut u = rig.updater();
    rig.http.enqueue(reply(304, &[], ""));
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Offer(_)));
    assert_eq!(rig.http.count(), 3);
    assert_eq!(
        rig.http.requests.lock().unwrap()[2].headers()["if-none-match"],
        "\"v2\""
    );
    fs::write(
        rig.phone
            .device()
            .unwrap()
            .files_dir
            .join("navylet-updates/check.json"),
        b"damaged",
    )
    .unwrap();
    rig.http.enqueue(reply(304, &[], ""));
    rig.http.standard();
    act(&mut u, Action::Later);
    act(&mut u, Action::Check);
    assert_eq!(rig.http.count(), 6);
    assert!(matches!(u.state, State::Offer(_)));
    assert!(
        !rig.http.requests.lock().unwrap()[3]
            .headers()
            .contains_key("if-none-match")
    );
    let store = Store::new(&rig.phone.device().unwrap()).unwrap();
    assert!(store.load_check("https://other.invalid").is_none());
}

#[test]
fn cdn_redirect_pinned_ids_and_no_request_to_latest_during_download() {
    let rig = Rig::new();
    let mut u = rig.offered();
    rig.http.enqueue(reply(
        302,
        &[(
            "location",
            "https://release-assets.githubusercontent.com/path?sig=synthetic",
        )],
        "",
    ));
    rig.http.enqueue(reply(200, &[], APK));
    u.act(Action::Download);
    u.act(Action::Download);
    u.enter();
    settle(&mut u);
    assert!(matches!(u.state, State::Ready(_)));
    assert_eq!(rig.http.count(), 4);
    let reqs = rig.http.requests.lock().unwrap();
    assert!(reqs[2].url().path().ends_with("/assets/18"));
    assert_eq!(
        reqs[3].url().host_str(),
        Some("release-assets.githubusercontent.com")
    );
    assert!(!reqs[3].headers().contains_key("x-github-api-version"));
}

#[test]
fn worker_finishes_with_no_frames_then_returns_to_a_single_verified_offer() {
    let rig = Rig::new();
    let mut u = rig.offered();
    u.resume();
    u.enter();
    assert!(matches!(u.state, State::Offer(_)));
    assert!(rig.phone.notifications.lock().unwrap().is_empty());
    rig.http.enqueue(reply(200, &[], APK));
    u.act(Action::Download);
    // No poll: the game may be completely suspended while the worker runs.
    spin(|| {
        rig.phone
            .notifications
            .lock()
            .unwrap()
            .last()
            .is_some_and(|e| e.2 == 0)
    });
    let events = rig.phone.notifications.lock().unwrap();
    assert_eq!(events[0].1, 0);
    assert!(events.iter().all(|e| e.0 == events[0].0));
    assert!(events.iter().any(|e| e.1 == APK.len() as u64 && e.1 == e.2));
    assert_eq!(events.iter().filter(|e| e.2 == 0).count(), 1);
    drop(events);
    u.resume();
    settle(&mut u);
    u.enter();
    assert!(matches!(u.state, State::Ready(_)));
    assert!(u.status_label().unwrap().contains("готово"));
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
    assert_eq!(rig.http.count(), 3);
    assert_eq!(rig.payloads().len(), 1);
}

#[test]
fn redirects_fail_closed_and_limit_loops() {
    for url in [
        "https://attacker.invalid",
        "https://api.github.com.bad.invalid",
        "https://release-assets.githubusercontent.com.bad.invalid/path",
        "https://u:p@api.github.com/a",
        "https://api.github.com:8443/test",
        "http://api.github.com/",
        "https://api.github.com@attacker.invalid/",
        "https://api.github.com./",
        "https://api.github.com/repos/other/project/releases/assets/18",
    ] {
        let rig = Rig::new();
        let mut u = rig.offered();
        rig.http.enqueue(reply(302, &[("location", url)], ""));
        act(&mut u, Action::Download);
        assert!(matches!(u.state, State::Error(_)), "{url}");
        assert_eq!(rig.http.count(), 3);
        assert!(rig.payloads().is_empty());
    }
    let rig = Rig::new();
    let mut u = rig.updater();
    for _ in 0..6 {
        rig.http
            .enqueue(reply(302, &[("location", "?loop=true")], ""));
    }
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Error(_)));
    assert_eq!(rig.http.count(), 6);
}

#[test]
fn network_and_rate_errors_are_explicit_and_bounded() {
    for (status, headers, expected) in [
        (403, vec![], "отказал"),
        (404, vec![], "Релиз пока недоступен"),
        (502, vec![], "Повторите позже"),
        (429, vec![], "1 мин"),
        (429, vec![("retry-after", "120")], "2 мин"),
        (
            403,
            vec![
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", "1798368180"),
            ],
            "3 мин",
        ),
    ] {
        let rig = Rig::new();
        let mut u = rig.updater();
        rig.http.enqueue(reply(status, &headers, ""));
        act(&mut u, Action::Check);
        assert!(u.view().text.contains(expected), "{:?}", u.state);
        if expected.contains("мин") {
            act(&mut u, Action::Check);
            assert_eq!(rig.http.count(), 1);
        }
    }
    let rig = Rig::new();
    let mut u = rig.updater();
    rig.http
        .replies
        .lock()
        .unwrap()
        .push_back(Err("TLS".into()));
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Error(_)));
    assert_eq!(rig.http.count(), 1);
}

#[test]
fn only_explicit_cancel_stops_a_stalled_background_transfer() {
    for reenter in [false, true] {
        let rig = Rig::new();
        let mut u = rig.offered();
        let mut resp = reply(200, &[], "");
        resp.body = Body::Stalled;
        rig.http.enqueue(resp);
        u.act(Action::Download);
        spin(|| rig.http.count() == 3);
        assert_eq!(rig.payloads().len(), 1);
        if reenter {
            for _ in 0..5 {
                u.resume();
                u.enter();
                u.act(Action::Download);
            }
        }
        assert_eq!(rig.http.count(), 3);
        assert_eq!(u.progress(), Some(0));
        assert!(u.view().text.contains("в фоне"));
        u.act(Action::Cancel);
        settle(&mut u);
        assert!(u.view().text.contains("отменена"));
        let events = rig.phone.notifications.lock().unwrap();
        assert_eq!(events[0].2, APK.len() as u64);
        assert_eq!(events.last(), Some(&(events[0].0, 0, 0)));
        assert!(rig.payloads().is_empty());
        assert_eq!(rig.phone.installs.load(Relaxed), 0);
    }
}

#[test]
fn memory_limits_and_corruption_rejected_even_without_content_length() {
    let rig = Rig::new();
    let mut u = rig.updater();
    rig.http
        .enqueue(reply(200, &[], vec![0; 2 * 1024 * 1024 + 1]));
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Error(_)));
    for response in [
        reply(200, &[("content-length", "32")], APK),
        reply(200, &[], &APK[1..]),
        reply(200, &[], vec![0; APK.len()]),
        reply(200, &[], vec![0; APK.len() + 1]),
    ] {
        let rig = Rig::new();
        let mut u = rig.offered();
        rig.http.enqueue(response);
        act(&mut u, Action::Download);
        assert!(matches!(u.state, State::Error(_)));
        assert!(rig.payloads().is_empty());
    }
    let rig = Rig::new();
    let mut u = rig.offered();
    rig.phone.device.lock().unwrap().free_bytes = 1;
    act(&mut u, Action::Download);
    assert!(u.view().text.contains("места"));
    assert_eq!(rig.http.count(), 2);
}

#[test]
fn apk_metadata_signature_and_library_all_required() {
    type Mutator = fn(&mut Package);
    let invalid: [Mutator; 9] = [
        |p| p.package.push_str(".debug"),
        |p| p.debuggable = true,
        |p| p.signers.clear(),
        |p| p.signers.push(PIN.into()),
        |p| p.signers = vec!["d".repeat(64)],
        |p| p.has_library = false,
        |p| p.version_code = 3,
        |p| p.version_name = "0.1.0".into(),
        |p| p.min_sdk = 34,
    ];
    for change in invalid {
        let rig = Rig::new();
        let mut u = rig.offered();
        change(&mut rig.phone.apk.lock().unwrap());
        rig.http.enqueue(reply(200, &[], APK));
        act(&mut u, Action::Download);
        assert!(matches!(u.state, State::Error(_)));
        assert!(rig.payloads().is_empty());
        assert_eq!(rig.phone.installs.load(Relaxed), 0);
    }
}

#[test]
fn manual_permission_return_never_starts_session() {
    let rig = Rig::new();
    let mut u = rig.ready();
    assert_eq!(rig.phone.checks.load(Relaxed), 0);
    act(&mut u, Action::Install);
    assert!(matches!(u.state, State::Access(_)));
    assert_eq!(rig.phone.settings.load(Relaxed), 0);
    act(&mut u, Action::Settings);
    u.resume();
    settle(&mut u);
    assert_eq!(rig.phone.settings.load(Relaxed), 1);
    assert!(matches!(u.state, State::Access(_)));
    act(&mut u, Action::Settings);
    rig.phone.permission.store(true, Relaxed);
    u.resume();
    settle(&mut u);
    assert!(matches!(u.state, State::Ready(_)));
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
    u.act(Action::Install);
    u.act(Action::Install);
    settle(&mut u);
    assert!(matches!(u.state, State::Awaiting));
    drop(u);
    let mut restored = rig.updater();
    assert!(matches!(restored.state, State::Awaiting));
    act(&mut restored, Action::Check);
    act(&mut restored, Action::Install);
    assert_eq!(rig.phone.installs.load(Relaxed), 1);
    *rig.phone.status.lock().unwrap() = InstallStatus::Failed("Отмена".into());
    restored.resume();
    settle(&mut restored);
    assert!(matches!(restored.state, State::Error(_)));
    assert!(restored.view().text.contains("Отмена"));
}

#[test]
fn digest_changed_while_streaming_to_session_discards_cached_apk() {
    let rig = Rig::new();
    let mut u = rig.ready();
    rig.phone.permission.store(true, Relaxed);
    rig.phone.copy_error.store(true, Relaxed);
    act(&mut u, Action::Install);
    assert_eq!(u.view().text, network::INVALID);
    assert!(rig.payloads().is_empty());
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
}

#[test]
fn secondary_limit_without_headers_retries_after_a_minute() {
    let rig = Rig::new();
    let mut u = rig.updater();
    rig.http.enqueue(reply(
        403,
        &[],
        json!({"message":"Secondary rate limit reached"}).to_string(),
    ));
    act(&mut u, Action::Check);
    assert!(u.view().text.contains("1 мин"));
    rig.phone.now.store(NOW + 59, Relaxed);
    act(&mut u, Action::Check);
    assert_eq!(rig.http.count(), 1);
    rig.http.standard();
    rig.phone.now.store(NOW + 60, Relaxed);
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Offer(_)));
    assert_eq!(rig.http.count(), 3);
}

#[test]
fn offer_shows_size_and_save_information_before_release_notes() {
    let rig = Rig::new();
    let u = rig.offered();
    let State::Offer(offer) = &u.state else {
        unreachable!()
    };
    let view = u.view();
    let (intro, notes) = view.text.split_once(&offer.manifest.notes_ru[0]).unwrap();
    assert!(intro.starts_with("Размер файла"));
    assert!(intro.contains("МиБ"));
    assert!(intro.contains("Прогресс сохранится"));
    assert!(intro.contains("игра закроется"));
    assert_eq!(
        format!("{}{notes}", offer.manifest.notes_ru[0]),
        offer.manifest.notes_ru.join("\n")
    );
}

#[test]
fn equal_and_older_versions_never_show_download() {
    for (code, expected) in [(2, "актуальная версия"), (3, "Установленная версия новее")]
    {
        let rig = Rig::new();
        rig.phone.device.lock().unwrap().installed.version_code = code;
        let mut u = rig.updater();
        rig.http.standard();
        act(&mut u, Action::Check);
        assert!(u.view().text.contains(expected));
        act(&mut u, Action::Download);
        assert_eq!(rig.http.count(), 2);
        assert!(rig.payloads().is_empty());
    }
}

#[test]
fn deferred_install_rechecks_apk_version_and_signer() {
    for fault in 0..5 {
        let rig = Rig::new();
        let mut u = rig.ready();
        act(&mut u, Action::Later);
        drop(u);
        let mut restored = rig.updater();
        assert!(matches!(restored.state, State::Ready(_)));
        rig.phone.permission.store(true, Relaxed);
        match fault {
            0 => fs::write(&rig.payloads()[0], vec![0; APK.len()]).unwrap(),
            1 => rig.phone.device.lock().unwrap().installed.version_code = 2,
            2 => rig.phone.apk.lock().unwrap().signers = vec!["e".repeat(64)],
            3 => rig.phone.now.store(NOW + TTL, Relaxed),
            _ => rig.phone.device.lock().unwrap().installed.signers.clear(),
        }
        act(&mut restored, Action::Install);
        assert!(matches!(restored.state, State::Error(_)));
        assert_eq!(rig.phone.installs.load(Relaxed), 0);
        assert!(rig.payloads().is_empty());
    }
}

#[test]
fn profile_write_error_blocks_install_and_new_version_cleans_cache() {
    let rig = Rig::new();
    let mut u = rig.ready();
    u.save_failed();
    act(&mut u, Action::Install);
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
    rig.phone.device.lock().unwrap().installed = rig.phone.apk.lock().unwrap().clone();
    *rig.phone.status.lock().unwrap() = InstallStatus::Installed;
    let updated = rig.updater();
    assert!(updated.view().text.contains("Установлена 0.1.1"));
    assert!(rig.payloads().is_empty());
}

#[path = "resume_tests.rs"]
mod resume;
