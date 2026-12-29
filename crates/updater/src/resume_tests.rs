use super::*;
use crate::network::{INVALID, OFFLINE};

const PREFIX: usize = 7;

fn interrupted(mut response: Reply, bytes: &[u8]) -> Reply {
    response.body = Body::Fake([Ok(bytes.to_vec()), Err(OFFLINE.into())].into());
    response
}

fn remaining(offset: usize) -> Reply {
    let range = format!("bytes {offset}-{}/{}", APK.len() - 1, APK.len());
    let length = (APK.len() - offset).to_string();
    reply(
        206,
        &[("content-range", &range), ("content-length", &length)],
        &APK[offset..],
    )
}

fn receipt(rig: &Rig) -> PathBuf {
    rig.phone
        .device()
        .unwrap()
        .files_dir
        .join("navylet-updates/partial.json")
}

fn paused(rig: &Rig) -> Updater {
    let mut u = rig.offered();
    rig.http
        .enqueue(interrupted(reply(200, &[], ""), &APK[..PREFIX]));
    rig.http.enqueue(reply(503, &[], ""));
    for _ in 0..2 {
        rig.http
            .replies
            .lock()
            .unwrap()
            .push_back(Err(OFFLINE.into()));
    }
    act(&mut u, Action::Download);
    assert!(
        matches!(u.state, State::Paused(_, n) if n == PREFIX as u64),
        "{:?}",
        u.state
    );
    assert_eq!(rig.http.count(), 6);
    assert_eq!(rig.payloads().len(), 1);
    assert_eq!(fs::read(&rig.payloads()[0]).unwrap(), &APK[..PREFIX]);
    assert!(receipt(rig).exists());
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
    u
}

#[test]
fn continue_preserves_the_displayed_checkpoint_before_the_worker_responds() {
    let rig = Rig::new();
    drop(paused(&rig));
    let mut u = rig.updater();
    rig.http.enqueue(remaining(PREFIX));
    u.act(Action::Download);
    assert_eq!(u.progress(), Some((PREFIX * 100 / APK.len()) as u8));
    settle(&mut u);
    assert!(matches!(u.state, State::Ready(_)));
}

#[test]
fn transient_errors_resume_from_latest_byte_through_validated_redirects() {
    let rig = Rig::new();
    let mut u = rig.offered();
    rig.http
        .enqueue(interrupted(reply(200, &[], ""), &APK[..3]));
    rig.http.enqueue(interrupted(remaining(3), &APK[3..PREFIX]));
    rig.http.enqueue(reply(
        302,
        &[(
            "location",
            "https://release-assets.githubusercontent.com/temp?sig=fixture",
        )],
        "",
    ));
    rig.http.enqueue(remaining(PREFIX));
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)), "{:?}", u.state);
    assert_eq!(rig.payloads().len(), 1);
    assert!(!receipt(&rig).exists());
    let requests = rig.http.requests.lock().unwrap();
    assert_eq!(requests.len(), 6);
    assert!(
        requests[..3]
            .iter()
            .all(|r| !r.headers().contains_key("range"))
    );
    assert_eq!(requests[3].headers()["range"], "bytes=3-");
    for req in &requests[4..] {
        assert_eq!(req.headers()["range"], "bytes=7-");
        assert_eq!(req.headers()["accept-encoding"], "identity");
        assert!(!req.headers().contains_key("if-none-match"));
    }
    assert!(requests[4].url().path().ends_with("/assets/18"));
    assert!(!requests[5].headers().contains_key("x-github-api-version"));
}

#[test]
fn pause_survives_restart_without_traffic_and_preserves_operation_boundaries() {
    let rig = Rig::new();
    drop(paused(&rig));
    let mut u = rig.updater();
    u.enter();
    u.resume();
    settle(&mut u);
    assert!(matches!(u.state, State::Paused(_, 7)));
    assert_eq!(rig.http.count(), 6);
    rig.http.enqueue(remaining(PREFIX));
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)), "{:?}", u.state);
    assert_eq!(rig.http.count(), 7);
    assert_eq!(
        rig.http.requests.lock().unwrap()[6].headers()["range"],
        "bytes=7-"
    );
    let events = rig.phone.notifications.lock().unwrap();
    let id = events.last().unwrap().0;
    assert_ne!(events[0].0, id);
    let total = APK.len() as u64;
    assert!(events.ends_with(&[
        (id, 0, total),
        (id, 7, total),
        (id, total, total),
        (id, 0, 0)
    ]));
    assert_eq!(rig.phone.installs.load(Relaxed), 0);
}

#[test]
fn killed_process_keeps_only_the_durable_prefix() {
    let rig = Rig::new();
    let u = rig.offered();
    let State::Offer(offer) = &u.state else {
        unreachable!()
    };
    {
        let store = Store::new(&rig.phone.device().unwrap()).unwrap();
        let mut file = store.stage(ORIGIN, offer, 42, NOW, None).unwrap();
        file.append(&APK[..PREFIX]).unwrap();
        file.append(b"uncommitted").unwrap();
    }
    drop(u);
    let mut u = rig.updater();
    assert!(matches!(u.state, State::Paused(_, 7)));
    assert_eq!(rig.http.count(), 2);
    rig.http.enqueue(remaining(PREFIX));
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)));
    assert_eq!(fs::read(&rig.payloads()[0]).unwrap(), APK);
}

#[test]
fn ignored_range_replaces_prefix_instead_of_appending() {
    let rig = Rig::new();
    let mut u = rig.offered();
    rig.http
        .enqueue(interrupted(reply(200, &[], ""), &APK[..PREFIX]));
    rig.http.enqueue(interrupted(reply(200, &[], ""), b""));
    rig.http.enqueue(reply(200, &[], APK));
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)), "{:?}", u.state);
    let req = rig.http.requests.lock().unwrap();
    assert_eq!(req[3].headers()["range"], "bytes=7-");
    assert_eq!(req[4].headers()["range"], "bytes=7-");
    assert_eq!(fs::read(&rig.payloads()[0]).unwrap(), APK);
}

#[test]
fn invalid_ranges_encoding_short_or_corrupt_suffix_are_never_accepted() {
    let mut duplicate = remaining(PREFIX);
    duplicate
        .headers
        .append("content-range", "bytes 0-0/1".parse().unwrap());
    let mut corrupted = remaining(PREFIX);
    corrupted.body = Body::Fake([Ok(vec![1; APK.len() - PREFIX])].into());
    let mut short = remaining(PREFIX);
    short.body = Body::Fake([Ok(APK[PREFIX..APK.len() - 1].to_vec())].into());
    let mut wrong_length = remaining(PREFIX);
    wrong_length
        .headers
        .insert("content-length", "1".parse().unwrap());
    let mut encoded = remaining(PREFIX);
    encoded
        .headers
        .insert("content-encoding", "gzip".parse().unwrap());
    let end = APK.len() - 1;
    let size = APK.len();
    for response in [
        duplicate,
        corrupted,
        short,
        wrong_length,
        encoded,
        reply(206, &[], &APK[PREFIX..]),
        reply(
            206,
            &[("content-range", &format!("bytes 6-{end}/{size}"))],
            &APK[PREFIX..],
        ),
        reply(
            206,
            &[("content-range", &format!("bytes 7-{size}/{size}"))],
            &APK[PREFIX..],
        ),
        reply(
            206,
            &[("content-range", &format!("bytes 7-{end}/*"))],
            &APK[PREFIX..],
        ),
        reply(
            200,
            &[("content-range", &format!("bytes 7-{end}/{size}"))],
            APK,
        ),
        reply(416, &[], ""),
    ] {
        let rig = Rig::new();
        let mut u = rig.offered();
        rig.http
            .enqueue(interrupted(reply(200, &[], ""), &APK[..PREFIX]));
        rig.http.enqueue(response);
        act(&mut u, Action::Download);
        assert_eq!(u.view().text, INVALID);
        assert_eq!(rig.http.count(), 4);
        assert!(rig.payloads().is_empty());
        assert!(!receipt(&rig).exists());
    }
}

#[test]
fn repeated_check_reuses_only_an_identical_offer() {
    let rig = Rig::new();
    let mut u = paused(&rig);
    rig.http.enqueue(reply(304, &[], ""));
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Paused(_, 7)));
    let mut replaced = latest();
    replaced["assets"][1]["id"] = json!(19);
    rig.http.enqueue(reply(200, &[], replaced.to_string()));
    rig.http.enqueue(reply(200, &[], metadata()));
    act(&mut u, Action::Check);
    assert!(matches!(u.state, State::Offer(_)));
    assert!(rig.payloads().is_empty());
    assert!(!receipt(&rig).exists());
    rig.http.enqueue(reply(200, &[], APK));
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)));
    let requests = rig.http.requests.lock().unwrap();
    let last = requests.last().unwrap();
    assert!(last.url().path().ends_with("/assets/19"));
    assert!(!last.headers().contains_key("range"));
}

#[test]
fn stale_ineligible_or_damaged_state_is_discarded_without_network() {
    for case in 0..6 {
        let rig = Rig::new();
        drop(paused(&rig));
        match case {
            0 => rig.phone.now.store(NOW + TTL, Relaxed),
            1 => rig.phone.device.lock().unwrap().installed.version_code = 2,
            2 => rig.phone.device.lock().unwrap().installed.signers.clear(),
            3 => fs::write(receipt(&rig), b"invalid").unwrap(),
            4 => fs::write(&rig.payloads()[0], b"short").unwrap(),
            _ => fs::remove_file(receipt(&rig).with_file_name("check.json")).unwrap(),
        }
        let u = rig.updater();
        assert!(!matches!(u.state, State::Paused(..)), "case {case}");
        assert!(rig.payloads().is_empty());
        assert!(!receipt(&rig).exists());
        assert_eq!(rig.http.count(), 6);
    }
}

#[test]
fn corrupt_prefix_and_wrong_signature_after_resume_are_discarded() {
    for prefix in [true, false] {
        let rig = Rig::new();
        let mut u = paused(&rig);
        if prefix {
            fs::write(&rig.payloads()[0], [0; PREFIX]).unwrap();
        } else {
            rig.phone.apk.lock().unwrap().signers.clear();
            rig.http.enqueue(remaining(PREFIX));
        }
        act(&mut u, Action::Download);
        assert_eq!(u.view().text, INVALID);
        assert_eq!(rig.http.count(), if prefix { 6 } else { 7 });
        assert!(rig.payloads().is_empty());
        assert!(!receipt(&rig).exists());
    }
}

#[test]
fn explicit_cancel_during_resume_discards_the_previous_checkpoint() {
    let rig = Rig::new();
    let mut u = paused(&rig);
    let mut stalled = remaining(PREFIX);
    stalled.body = Body::Stalled;
    rig.http.enqueue(stalled);
    u.act(Action::Download);
    spin(|| rig.http.count() == 7);
    u.act(Action::Cancel);
    settle(&mut u);
    assert!(u.view().text.contains("отменена"));
    assert!(rig.payloads().is_empty());
    assert!(!receipt(&rig).exists());
    assert!(matches!(rig.updater().state, State::Idle));
}

#[test]
fn rate_limit_pauses_requests_without_destroying_a_valid_prefix() {
    for status in [429, 503] {
        let rig = Rig::new();
        let mut u = rig.offered();
        rig.http
            .enqueue(interrupted(reply(200, &[], ""), &APK[..PREFIX]));
        rig.http
            .enqueue(reply(status, &[("retry-after", "120")], ""));
        act(&mut u, Action::Download);
        assert!(u.view().text.contains("2 мин"));
        assert_eq!(rig.http.count(), 4);
        assert!(receipt(&rig).exists());
        act(&mut u, Action::Check);
        assert_eq!(rig.http.count(), 4);
        rig.phone.now.store(NOW + 120, Relaxed);
        rig.http.enqueue(reply(304, &[], ""));
        act(&mut u, Action::Check);
        assert!(matches!(u.state, State::Paused(_, 7)));
        rig.http.enqueue(remaining(PREFIX));
        act(&mut u, Action::Download);
        assert!(matches!(u.state, State::Ready(_)));
    }
}

#[test]
fn resume_counts_existing_bytes_toward_free_space_without_reducing_install_reserve() {
    let rig = Rig::new();
    let mut u = paused(&rig);
    let needed = 2 * APK.len() as u64 + crate::storage::RESERVE - PREFIX as u64;
    rig.phone.device.lock().unwrap().free_bytes = needed - 1;
    act(&mut u, Action::Download);
    assert!(u.view().text.contains("места"));
    assert!(receipt(&rig).exists());
    assert_eq!(rig.http.count(), 6);
    drop(u);
    rig.phone.device.lock().unwrap().free_bytes = needed;
    let mut resumed = rig.updater();
    rig.http.enqueue(remaining(PREFIX));
    act(&mut resumed, Action::Download);
    assert!(matches!(resumed.state, State::Ready(_)));
}

#[test]
fn empty_transport_failure_does_not_leave_a_resumable_download() {
    let rig = Rig::new();
    let mut u = rig.offered();
    for _ in 0..4 {
        rig.http
            .replies
            .lock()
            .unwrap()
            .push_back(Err(OFFLINE.into()));
    }
    act(&mut u, Action::Download);
    assert_eq!(u.view().text, OFFLINE);
    assert_eq!(rig.http.count(), 6);
    assert!(rig.payloads().is_empty());
    assert!(!receipt(&rig).exists());
    assert!(matches!(rig.updater().state, State::Idle));
}

// Только loopback на случайном порту. Проверяет поведение reqwest при обрыве
// ответа с Content-Length без доступа к GitHub и без изменения HTTPS-клиента.
#[test]
fn truncated_http_connection_retries_from_the_offset_seen_on_the_wire() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    struct LocalAsset {
        address: std::net::SocketAddr,
        metadata: Arc<FakeHttp>,
    }
    impl Transport for LocalAsset {
        fn execute(
            &self,
            mut req: Request,
        ) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + '_>> {
            if !req.url().path().ends_with("/assets/18") {
                return self.metadata.execute(req);
            }
            Box::pin(async move {
                assert_eq!(req.url().host_str(), Some("api.github.com"));
                *req.url_mut() = format!("http://{}/asset", self.address).parse().unwrap();
                let client = reqwest::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .timeout(Duration::from_secs(3))
                    .build()
                    .unwrap();
                let response = client.execute(req).await.unwrap();
                Ok(Reply {
                    status: response.status().as_u16(),
                    headers: response.headers().clone(),
                    body: Body::Http(response),
                })
            })
        }
    }
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = socket.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for part in [false, true] {
            let (mut connection, _) = socket.accept().unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let headers = BufReader::new(&connection)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .to_ascii_lowercase();
            let size = APK.len();
            if part {
                assert!(headers.contains("range: bytes=7-"));
                write!(connection,
                    "HTTP/1.1 206 Partial Content\r\nConnection: close\r\nContent-Length: {}\r\nContent-Range: bytes 7-{}/{size}\r\n\r\n",
                    size-PREFIX, size-1).unwrap();
                connection.write_all(&APK[PREFIX..]).unwrap();
            } else {
                assert!(!headers.contains("range:"));
                write!(
                    connection,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {size}\r\n\r\n"
                )
                .unwrap();
                connection.write_all(&APK[..PREFIX]).unwrap();
            }
        }
    });
    let rig = Rig::new();
    let mut svc = Service::new(rig.phone.clone());
    svc.transport = Arc::new(LocalAsset {
        address,
        metadata: rig.http.clone(),
    });
    svc.clock = rig.phone.clone();
    svc.pin = PIN;
    svc.origin = ORIGIN;
    svc.disabled = false;
    svc.package = STABLE_PACKAGE;
    let mut u = Updater::with_service(svc);
    settle(&mut u);
    rig.http.standard();
    act(&mut u, Action::Check);
    act(&mut u, Action::Download);
    assert!(matches!(u.state, State::Ready(_)), "{:?}", u.state);
    server.join().unwrap();
    assert_eq!(rig.http.count(), 2);
    assert_eq!(fs::read(&rig.payloads()[0]).unwrap(), APK);
}
