use crate::{MAX_APK, MAX_MANIFEST, apk_name, lower_hex, valid_tag};
use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, HeaderMap,
    IF_NONE_MATCH, LOCATION, RANGE, USER_AGENT,
};
use reqwest::{Client, Method, Request, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::future::Future;
use std::io::Write;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

pub(crate) const INVALID: &str = "Не удалось проверить обновление. Текущая игра сохранена";
pub(crate) const STORAGE: &str = "Не удалось записать файл. Проверьте свободное место";
pub(crate) const OFFLINE: &str =
    "Не удалось связаться с сервером. Проверьте интернет и повторите позже";
pub(crate) const TEMPORARY: &str = "Сервер временно недоступен. Повторите позже";
const BAD_HOST: &str = "Неизвестный адрес загрузки. Проверьте официальный выпуск вручную";
const API: &str = "/repos/yavasilek/na-vylet/releases";
const MAX_LATEST: u64 = 2 * 1024 * 1024;
const CDN: &str = "release-assets.githubusercontent.com";

pub(crate) trait Clock: Send + Sync {
    fn now(&self) -> u64;
}

pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        UNIX_EPOCH.elapsed().unwrap_or_default().as_secs()
    }
}

pub(crate) trait Transport: Send + Sync {
    fn execute(&self, req: Request) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + '_>>;
}

pub(crate) struct Https;

/// Приёмка выпуска на ПК тем же анонимным клиентом, что используется в игре.
/// В Android нет команды, которая бы автоматически загружала весь комплект.
#[cfg(not(target_os = "android"))]
pub fn verify_published(expected: &crate::Manifest) -> Result<(), String> {
    if cfg!(feature = "e2e") || expected.application_id != crate::STABLE_PACKAGE {
        return Err(INVALID.into());
    }
    let http = Network {
        transport: &Https,
        clock: &SystemClock,
        blocked_until: &AtomicU64::new(0),
        version: &expected.version_name,
        origin: "https://api.github.com",
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| OFFLINE)?;
    runtime.block_on(async {
        let mut bytes = Vec::new();
        http.get(None, None)
            .await?
            .copy(&mut bytes, MAX_LATEST, None, |_| {})
            .await?;
        let selected = Selection::parse(&bytes)?;
        let latest: Latest = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        let checksum = format!("{}.sha256", expected.apk_name);
        let mut matches = latest.assets.iter().filter(|asset| asset.name == checksum);
        let sidecar = matches.next().ok_or(INVALID)?;
        if selected.tag != expected.tag
            || selected.apk.size != expected.size_bytes
            || !sidecar.valid(&checksum, MAX_MANIFEST)
            || matches.next().is_some()
        {
            return Err(INVALID.into());
        }
        let manifest = http.manifest(&selected.manifest).await?;
        let md = crate::Manifest::parse(&manifest, crate::STABLE_PACKAGE).map_err(|_| INVALID)?;
        if md != *expected
            || http.manifest(sidecar).await?
                != format!("{}  {}\n", md.sha256, md.apk_name).as_bytes()
        {
            return Err(INVALID.into());
        }
        let hash = http
            .apk(&selected.apk, &mut std::io::sink(), |_| {})
            .await?;
        if hash != md.sha256 {
            return Err(INVALID.into());
        }
        Ok(())
    })
}

impl Transport for Https {
    fn execute(&self, req: Request) -> Pin<Box<dyn Future<Output = Result<Reply, String>> + '_>> {
        Box::pin(async move {
            // Каждый запрос явно проверен. Нет cookie, токенов и автоматических переходов.
            let builder = Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .https_only(true)
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(30));
            #[cfg(feature = "e2e")]
            let builder = match option_env!("NAVYLET_E2E_CA_PEM") {
                Some(pem) if !pem.is_empty() => {
                    builder.tls_built_in_root_certs(false).add_root_certificate(
                        reqwest::Certificate::from_pem(pem.as_bytes()).map_err(|_| INVALID)?,
                    )
                }
                _ => builder,
            };
            let client = builder.build().map_err(|_| OFFLINE)?;
            let response = client.execute(req).await.map_err(|_| OFFLINE)?;
            Ok(Reply {
                status: response.status().as_u16(),
                headers: response.headers().clone(),
                body: Body::Http(response),
            })
        })
    }
}

pub(crate) enum Body {
    Http(reqwest::Response),
    #[cfg(test)]
    Fake(std::collections::VecDeque<Result<Vec<u8>, String>>),
    #[cfg(test)]
    Stalled,
}

impl Body {
    pub(crate) async fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self {
            Self::Http(response) => response
                .chunk()
                .await
                .map(|v| v.map(|bytes| bytes.to_vec()))
                .map_err(|_| OFFLINE.to_string()),
            #[cfg(test)]
            Self::Fake(chunks) => chunks.pop_front().transpose(),
            #[cfg(test)]
            Self::Stalled => std::future::pending().await,
        }
    }
}

pub(crate) struct Reply {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Body,
}

impl Reply {
    async fn copy(
        self,
        out: &mut dyn Write,
        max: u64,
        asset: Option<&Asset>,
        mut progress: impl FnMut(u64),
    ) -> Result<String, String> {
        let hinted = self
            .headers
            .get(CONTENT_LENGTH)
            .map(|v| {
                v.to_str()
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or(INVALID)
            })
            .transpose()?;
        if hinted.is_some_and(|v| v > max || asset.is_some_and(|a| v != a.size)) {
            return Err(INVALID.into());
        }
        let mut stream = self.body;
        let mut sha = Sha256::new();
        let mut written = 0u64;
        while let Some(chunk) = stream.next().await? {
            written += chunk.len() as u64;
            if written > max || asset.is_some_and(|a| written > a.size) {
                return Err(INVALID.into());
            }
            out.write_all(&chunk).map_err(|_| STORAGE)?;
            sha.update(chunk);
            progress(written);
        }
        let hash = format!("{:x}", sha.finalize());
        if written == 0
            || hinted.is_some_and(|v| v != written)
            || asset.is_some_and(|a| a.size != written || !a.matches(&hash))
        {
            return Err(INVALID.into());
        }
        Ok(hash)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Asset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub state: String,
    pub digest: Option<String>,
}

impl Asset {
    pub(crate) fn matches(&self, hash: &str) -> bool {
        self.digest
            .as_deref()
            .is_none_or(|v| v.strip_prefix("sha256:") == Some(hash))
    }

    fn valid(&self, name: &str, max: u64) -> bool {
        self.id > 0
            && self.state == "uploaded"
            && self.name == name
            && (1..=max).contains(&self.size)
            && self
                .digest
                .as_ref()
                .is_none_or(|d| d.strip_prefix("sha256:").is_some_and(|h| lower_hex(h, 64)))
    }
}

#[derive(Deserialize)]
struct Latest {
    id: u64,
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Selection {
    pub id: u64,
    pub tag: String,
    pub manifest: Asset,
    pub apk: Asset,
}

impl Selection {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let latest: Latest = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
        if latest.draft
            || latest.prerelease
            || latest.published_at.is_empty()
            || !valid_tag(&latest.tag_name)
        {
            return Err(INVALID.into());
        }
        let unique = |name: &str| -> Result<Asset, String> {
            let mut assets = latest.assets.iter().filter(|v| v.name == name);
            let first = assets.next().ok_or(INVALID)?;
            if assets.next().is_some() {
                return Err(INVALID.into());
            }
            Ok(first.clone())
        };
        let selected = Selection {
            id: latest.id,
            manifest: unique("release.json")?,
            apk: unique(&apk_name(&latest.tag_name))?,
            tag: latest.tag_name,
        };
        if !selected.valid() {
            return Err(INVALID.into());
        }
        Ok(selected)
    }

    pub(crate) fn valid(&self) -> bool {
        self.id > 0
            && valid_tag(&self.tag)
            && self.manifest.id != self.apk.id
            && self.manifest.valid("release.json", MAX_MANIFEST)
            && self.apk.valid(&apk_name(&self.tag), MAX_APK)
    }
}

/// Origin зафиксирован в сборке. В основной линии отсутствует код выбора сервера E2E.
pub(crate) fn origin() -> &'static str {
    #[cfg(feature = "e2e")]
    {
        option_env!("NAVYLET_E2E_ORIGIN").unwrap_or("")
    }
    #[cfg(not(feature = "e2e"))]
    {
        "https://api.github.com"
    }
}

pub(crate) struct Network<'a> {
    pub transport: &'a dyn Transport,
    pub clock: &'a dyn Clock,
    pub blocked_until: &'a AtomicU64,
    pub version: &'a str,
    pub origin: &'a str,
}

// ADB cannot always bind privileged ports on a stock Android emulator.
// Only the isolated E2E flavour uses the local HTTPS fixture on 8443.
fn expected_port(origin: &str) -> u16 {
    if cfg!(all(feature = "e2e", target_os = "android")) && origin == "https://localhost:8443" {
        8443
    } else {
        443
    }
}

fn origin_url(origin: &str) -> Result<Url, String> {
    let parsed = Url::parse(origin).map_err(|_| BAD_HOST)?;
    if parsed.origin().ascii_serialization() != origin
        || parsed.scheme() != "https"
        || parsed.port_or_known_default() != Some(expected_port(origin))
        || parsed.host_str().is_none()
    {
        return Err(BAD_HOST.into());
    }
    Ok(parsed)
}

fn check_url(url: &Url, api: &Url, asset: bool) -> Result<(), String> {
    if url.scheme() != "https"
        || url.port_or_known_default() != api.port_or_known_default()
        || url.fragment().is_some()
        || url.password().is_some()
        || !url.username().is_empty()
        || !(url.host_str() == api.host_str()
            || (asset && url.host_str() == Some(CDN) && url.port_or_known_default() == Some(443)))
    {
        return Err(BAD_HOST.into());
    }
    Ok(())
}

fn header<'a>(headers: &'a HeaderMap, key: &str) -> Option<&'a str> {
    headers.get(key)?.to_str().ok()
}

fn rate(headers: &HeaderMap, status: u16, now: u64) -> Option<u64> {
    let retry = header(headers, "retry-after");
    let reset = header(headers, "x-ratelimit-reset").and_then(|s| s.parse::<u64>().ok());
    // GitHub также присылает reset в обычных ответах с ненулевым остатком.
    let remaining = header(headers, "x-ratelimit-remaining");
    if status != 429
        && retry.is_none()
        && remaining != Some("0")
        && (remaining.is_some() || reset.is_none())
    {
        return None;
    }
    let retry_at = retry.and_then(|v| {
        v.parse::<u64>()
            .ok()
            .map(|s| now.saturating_add(s))
            .or_else(|| {
                httpdate::parse_http_date(v)
                    .ok()?
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs())
            })
    });
    Some(
        retry_at
            .into_iter()
            .chain(reset)
            .filter(|v| *v > now)
            .max()
            .unwrap_or(now.saturating_add(60)),
    )
}

fn wait_message(delay: u64) -> String {
    format!(
        "Лимит запросов. Повторите через {} мин.",
        delay.div_ceil(60).max(1)
    )
}

impl Network<'_> {
    async fn get(&self, asset_id: Option<u64>, etag: Option<&str>) -> Result<Reply, String> {
        self.request(asset_id, etag, 0).await
    }

    async fn request(
        &self,
        asset_id: Option<u64>,
        etag: Option<&str>,
        offset: u64,
    ) -> Result<Reply, String> {
        let now = self.clock.now();
        let blocked_until = self.blocked_until.load(Ordering::Relaxed);
        if blocked_until > now {
            return Err(wait_message(blocked_until - now));
        }
        let api = origin_url(self.origin)?;
        let mut url = api.clone();
        let path = match asset_id {
            Some(id) => format!("{API}/assets/{id}"),
            None => format!("{API}/latest"),
        };
        url.set_path(&path);
        for redirects in 0..=5 {
            check_url(&url, &api, asset_id.is_some())?;
            if url.host_str() == api.host_str() && url.path() != path {
                return Err(BAD_HOST.into());
            }
            let mut req = Request::new(Method::GET, url.clone());
            let h = req.headers_mut();
            h.insert(
                USER_AGENT,
                format!("NaVylet-Android/{}", self.version)
                    .parse()
                    .map_err(|_| INVALID)?,
            );
            h.insert(ACCEPT_ENCODING, "identity".parse().unwrap());
            if offset > 0 {
                h.insert(
                    RANGE,
                    format!("bytes={offset}-").parse().map_err(|_| INVALID)?,
                );
            }
            h.insert(
                ACCEPT,
                if asset_id.is_some() {
                    "application/octet-stream"
                } else {
                    "application/vnd.github+json"
                }
                .parse()
                .unwrap(),
            );
            if url.host_str() == api.host_str() {
                h.insert("x-github-api-version", "2026-03-10".parse().unwrap());
                if let Some(tag) = etag {
                    h.insert(IF_NONE_MATCH, tag.parse().map_err(|_| INVALID)?);
                }
            }
            let reply = self.transport.execute(req).await?;
            match reply.status {
                200 => return Ok(reply),
                206 if offset > 0 => return Ok(reply),
                304 if asset_id.is_none() => return Ok(reply),
                301 | 302 | 303 | 307 | 308 if redirects < 5 => {
                    let location = reply
                        .headers
                        .get(LOCATION)
                        .and_then(|h| h.to_str().ok())
                        .ok_or(BAD_HOST)?;
                    url = url.join(location).map_err(|_| BAD_HOST)?;
                }
                403 | 429 => {
                    let now = self.clock.now();
                    let mut limit = rate(&reply.headers, reply.status, now);
                    if limit.is_none() {
                        // Вторичный лимит GitHub может быть указан только в message.
                        let mut data = Vec::new();
                        if reply.copy(&mut data, 8192, None, |_| {}).await.is_ok()
                            && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&data)
                            && json["message"]
                                .as_str()
                                .is_some_and(|s| s.to_ascii_lowercase().contains("rate limit"))
                        {
                            limit = Some(now.saturating_add(60));
                        }
                    }
                    if let Some(until) = limit {
                        self.blocked_until.store(until, Ordering::Relaxed);
                        return Err(wait_message(until.saturating_sub(now)));
                    }
                    return Err("GitHub отказал в доступе".into());
                }
                404 => return Err("Релиз пока недоступен".into()),
                408 | 500..=599 if reply.headers.contains_key("retry-after") => {
                    let now = self.clock.now();
                    if let Some(until) = rate(&reply.headers, reply.status, now) {
                        self.blocked_until.store(until, Ordering::Relaxed);
                        return Err(wait_message(until.saturating_sub(now)));
                    }
                    return Err(TEMPORARY.into());
                }
                408 | 500..=599 => return Err(TEMPORARY.into()),
                _ => return Err(INVALID.into()),
            }
        }
        Err(INVALID.into())
    }

    pub(crate) async fn latest(
        &self,
        etag: Option<&str>,
    ) -> Result<Option<(Selection, String)>, String> {
        let mut reply = self.get(None, etag).await?;
        if reply.status == 304 {
            if etag.is_some() {
                return Ok(None);
            }
            reply = self.get(None, None).await?;
            if reply.status == 304 {
                return Err(INVALID.into());
            }
        }
        let tag = reply
            .headers
            .get(ETAG)
            .and_then(|h| h.to_str().ok())
            .filter(|s| s.len() <= 512)
            .unwrap_or_default()
            .to_owned();
        let mut data = Vec::new();
        reply.copy(&mut data, MAX_LATEST, None, |_| {}).await?;
        Ok(Some((Selection::parse(&data)?, tag)))
    }

    pub(crate) async fn manifest(&self, asset: &Asset) -> Result<Vec<u8>, String> {
        let mut data = Vec::new();
        self.get(Some(asset.id), None)
            .await?
            .copy(&mut data, MAX_MANIFEST, Some(asset), |_| {})
            .await?;
        Ok(data)
    }

    /// Каждый повтор начинает путь с проверенного asset ID. Временные URL CDN
    /// не сохраняем. Если сервер проигнорировал Range, 200 означает полный файл.
    pub(crate) async fn apk_response(&self, asset: &Asset, offset: u64) -> Result<Reply, String> {
        if offset >= asset.size || asset.size > MAX_APK {
            return Err(INVALID.into());
        }
        let response = self.request(Some(asset.id), None, offset).await?;
        let h = &response.headers;
        for key in [CONTENT_RANGE, CONTENT_LENGTH, CONTENT_ENCODING] {
            if h.get_all(key).iter().count() > 1 {
                return Err(INVALID.into());
            }
        }
        let expected = if response.status == 206 {
            let range = format!("bytes {offset}-{}/{}", asset.size - 1, asset.size);
            if !header(h, "content-range").is_some_and(|v| v.eq_ignore_ascii_case(&range)) {
                return Err(INVALID.into());
            }
            asset.size - offset
        } else {
            if h.contains_key(CONTENT_RANGE) {
                return Err(INVALID.into());
            }
            asset.size
        };
        if h.get(CONTENT_LENGTH).is_some_and(|v| {
            !v.as_bytes().iter().all(u8::is_ascii_digit)
                || v.to_str().ok().and_then(|s| s.parse::<u64>().ok()) != Some(expected)
        }) || h
            .get(CONTENT_ENCODING)
            .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
        {
            return Err(INVALID.into());
        }
        Ok(response)
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) async fn apk(
        &self,
        asset: &Asset,
        out: &mut dyn Write,
        progress: impl FnMut(u64),
    ) -> Result<String, String> {
        self.get(Some(asset.id), None)
            .await?
            .copy(out, MAX_APK, Some(asset), progress)
            .await
    }
}
