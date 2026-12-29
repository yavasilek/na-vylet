use crate::network::{
    Asset, Clock, Https, INVALID, Network, OFFLINE, STORAGE, SystemClock, TEMPORARY, Transport,
    origin,
};
use crate::storage::{Check, Incomplete, Offer, RESERVE, Ready, Stage, Store, verify_file};
use crate::{Decision, Device, InstallStatus, Manifest, Platform, lower_hex};
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use tokio::sync::Notify;

pub(crate) const CANCELLED: &str = "Операция отменена";
const SPACE: &str = "Недостаточно места для загрузки и установки";
const DEV: &str = "Тестовая сборка не устанавливает обновления основного канала";
const RETRIES: u32 = 3;

pub(crate) enum Job {
    Refresh { after_settings: bool },
    Check,
    Download(Arc<Offer>),
    Install(Arc<Ready>),
    Settings(Arc<Ready>),
}

#[derive(Debug)]
pub(crate) enum State {
    Idle,
    Checking,
    Offer(Arc<Offer>),
    Paused(Arc<Offer>, u64),
    Downloading(u64, u64),
    Verifying,
    Ready(Arc<Ready>),
    Access(Arc<Ready>),
    Awaiting,
    Message(String),
    Error(String),
}

pub(crate) enum Event {
    Info(String, Option<u64>),
    Progress(u64, u64),
    Verifying,
    Finished(Result<State, String>),
}

pub(crate) struct Signal {
    pub id: u64,
    pub saved: u64,
    pub cancel: Arc<Cancellation>,
    pub sender: mpsc::Sender<(u64, Event)>,
}

#[derive(Default)]
pub(crate) struct Cancellation {
    requested: AtomicBool,
    wake: Notify,
}

impl Cancellation {
    pub fn stop(&self) {
        self.requested.store(true, Ordering::Release);
        self.wake.notify_one();
    }
    pub fn requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }
    fn check(&self) -> Result<(), String> {
        if self.requested() {
            return Err(CANCELLED.into());
        }
        Ok(())
    }
}

impl Signal {
    pub fn send(&self, value: Event) {
        let _ = self.sender.send((self.id, value));
    }
}

pub(crate) struct Service {
    pub platform: Arc<dyn Platform>,
    pub transport: Arc<dyn Transport>,
    pub clock: Arc<dyn Clock>,
    pub package: &'static str,
    pub pin: &'static str,
    pub origin: &'static str,
    pub blocked_until: AtomicU64,
    pub disabled: bool,
}

impl Service {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        #[cfg(feature = "e2e")]
        let (package, pin) = (
            "com.yavasilek.navylet.e2e",
            option_env!("NAVYLET_E2E_SIGNER_SHA256"),
        );
        #[cfg(not(feature = "e2e"))]
        let (package, pin) = (crate::STABLE_PACKAGE, option_env!("NAVYLET_SIGNER_SHA256"));
        Self {
            platform,
            package,
            pin: pin.unwrap_or_default(),
            origin: origin(),
            blocked_until: AtomicU64::new(0),
            disabled: cfg!(feature = "dev"),
            transport: Arc::new(Https),
            clock: Arc::new(SystemClock),
        }
    }

    pub fn execute(&self, job: Job, signal: &Signal) -> Result<State, String> {
        let device = self.platform.device()?;
        let store = Store::new(&device)?;
        let cached = store.load_check(self.origin).filter(|c| {
            c.at <= self.clock.now() && c.offer.decision(&device, self.package, self.pin).is_ok()
        });
        signal.send(Event::Info(
            device.installed.version_name.clone(),
            cached.as_ref().map(|c| c.at),
        ));
        match self.platform.status()? {
            InstallStatus::Pending => return Ok(State::Awaiting),
            InstallStatus::Failed(reason) => {
                if reason == INVALID {
                    store.cleanup(None);
                }
                return Err(reason);
            }
            InstallStatus::Installed => {
                store.cleanup(None);
                return Ok(State::Message(format!(
                    "Установлена {}",
                    device.installed.version_name
                )));
            }
            InstallStatus::None => {}
        }
        let ready = store
            .load_ready(self.origin, self.clock.now())
            .filter(|r| r.offer.eligible(&device, self.package, self.pin));
        let partial = cached
            .as_ref()
            .filter(|c| ready.is_none() && c.offer.eligible(&device, self.package, self.pin))
            .and_then(|c| store.load_partial(self.origin, &c.offer, self.clock.now()));
        store.cleanup_except(
            ready.as_ref().map(|r| r.operation),
            partial.as_ref().map(|p| p.operation),
        );
        if self.disabled || device.installed.debuggable || self.package != device.installed.package
        {
            return Ok(State::Message(DEV.into()));
        }
        if let Job::Refresh { after_settings } = job {
            if let Some(payload) = ready {
                if after_settings && !self.platform.can_install()? {
                    return Ok(State::Access(Arc::new(payload)));
                }
                return Ok(State::Ready(Arc::new(payload)));
            }
            if let (Some(check), Some(saved)) = (cached, partial) {
                return Ok(State::Paused(Arc::new(check.offer), saved.bytes));
            }
            return Ok(State::Idle);
        }
        if device.api != 0 && !lower_hex(self.pin, 64) {
            return Err("Для этой сборки не настроен сертификат издателя".into());
        }
        match job {
            Job::Install(r) => self.install(&device, &store, &r, signal.id),
            Job::Settings(r) => {
                self.platform.settings()?;
                Ok(State::Access(r))
            }
            Job::Check | Job::Download(_) => {
                let download = matches!(job, Job::Download(_));
                let network = Network {
                    transport: self.transport.as_ref(),
                    clock: self.clock.as_ref(),
                    blocked_until: &self.blocked_until,
                    version: &device.installed.version_name,
                    origin: self.origin,
                };
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| OFFLINE)?;
                let result = runtime.block_on(async {
                    tokio::select! {
                        biased;
                        _ = signal.cancel.wake.notified() => Err(CANCELLED.to_string()),
                        result = async {
                            if let Job::Download(offer) = job {
                                self.download(&device, &store, &network, signal, offer).await
                            } else {
                                self.check(&device, &store, &network, signal, cached).await
                            }
                        } => result,
                    }
                });
                // Системный резолвер может ещё завершать уже отменённое разрешение имени.
                runtime.shutdown_background();
                // Отмена через select! возможна ещё до открытия сохранённого файла.
                if download && signal.cancel.requested() {
                    store.cleanup(None);
                    return Err(CANCELLED.into());
                }
                if download
                    && result.as_ref().is_err_and(|error| error != SPACE)
                    && self.blocked_until.load(Ordering::Relaxed) <= self.clock.now()
                {
                    store.cleanup(None);
                }
                result
            }
            Job::Refresh { .. } => unreachable!(),
        }
    }

    async fn check(
        &self,
        device: &Device,
        store: &Store,
        network: &Network<'_>,
        signal: &Signal,
        cached: Option<Check>,
    ) -> Result<State, String> {
        let etag = cached
            .as_ref()
            .map(|c| c.etag.as_str())
            .filter(|tag| !tag.is_empty());
        let mut check = match network.latest(etag).await? {
            None => cached.ok_or(INVALID)?,
            Some((selected, etag)) => {
                let bytes = network.manifest(&selected.manifest).await?;
                let manifest = Manifest::parse(&bytes, self.package).map_err(|_| INVALID)?;
                Check {
                    origin: self.origin.into(),
                    etag,
                    at: 0,
                    offer: Offer { selected, manifest },
                }
            }
        };
        signal.cancel.check()?;
        let decision = check.offer.decision(device, self.package, self.pin)?;
        check.at = self.clock.now();
        store.save_check(&check)?;
        signal.send(Event::Info(
            device.installed.version_name.clone(),
            Some(check.at),
        ));
        if let Some(saved) = store.load_partial(self.origin, &check.offer, check.at)
            && decision == Decision::OfferDownload
        {
            return Ok(State::Paused(Arc::new(check.offer), saved.bytes));
        }
        store.discard_partial();
        match decision {
            Decision::NoUpdate => Ok(State::Message(
                if check.offer.manifest.version_code < device.installed.version_code {
                    "Установленная версия новее"
                } else {
                    "У вас актуальная версия"
                }
                .into(),
            )),
            Decision::IncompatibleDevice if device.api == 0 => Ok(State::Message(
                "Выпуск доступен для Android. Установка на ПК отключена".into(),
            )),
            Decision::IncompatibleDevice => Ok(State::Message(
                "Эта версия не подходит для устройства".into(),
            )),
            Decision::OfferDownload => Ok(State::Offer(Arc::new(check.offer))),
            _ => Err(INVALID.into()),
        }
    }

    async fn transfer(
        &self,
        network: &Network<'_>,
        signal: &Signal,
        asset: &Asset,
        stage: &mut Stage<'_>,
    ) -> Result<(), String> {
        let progress = |bytes| {
            signal.send(Event::Progress(bytes, asset.size));
            self.platform
                .download_progress(signal.id, bytes, asset.size);
        };
        let mut last = stage.bytes();
        signal.cancel.check()?;
        if signal.saved != last {
            progress(last);
        }
        let mut retries = 0;
        loop {
            signal.cancel.check()?;
            let result: Result<(), String> = async {
                let mut response = network.apk_response(asset, stage.bytes()).await?;
                let mut restart = response.status == 200 && stage.bytes() > 0;
                while let Some(chunk) = response.body.next().await? {
                    signal.cancel.check()?;
                    if chunk.is_empty() {
                        continue;
                    }
                    if restart {
                        // Если соединение прервалось ещё до первого байта ответа
                        // 200, предыдущий префикс остаётся пригодным.
                        stage.restart()?;
                        last = 0;
                        progress(last);
                        restart = false;
                    }
                    stage.append(&chunk)?;
                    let done = stage.bytes();
                    if done >= last + 256 * 1024 || done == asset.size {
                        last = done;
                        progress(done);
                    }
                }
                if stage.bytes() != asset.size {
                    // Обрыв ответа с объявленной длиной reqwest возвращает
                    // ошибкой. Чистый EOF у короткого тела — нарушение протокола.
                    return Err(INVALID.into());
                }
                Ok(())
            }
            .await;
            match result {
                Err(error)
                    if matches!(error.as_str(), OFFLINE | TEMPORARY)
                        && stage.bytes() < asset.size =>
                {
                    stage.checkpoint()?;
                    if last != stage.bytes() {
                        last = stage.bytes();
                        progress(last);
                    }
                    if retries == RETRIES {
                        return Err(error);
                    }
                    let base = if cfg!(test) {
                        Duration::from_millis(2)
                    } else {
                        Duration::from_secs(1)
                    };
                    tokio::time::sleep(base * (1 << retries)).await;
                    retries += 1;
                }
                other => return other,
            }
        }
    }

    async fn download(
        &self,
        device: &Device,
        store: &Store,
        network: &Network<'_>,
        signal: &Signal,
        offer: Arc<Offer>,
    ) -> Result<State, String> {
        if !offer.eligible(device, self.package, self.pin) {
            return Err(INVALID.into());
        }
        let size = offer.manifest.size_bytes;
        let now = self.clock.now();
        let partial = store.load_partial(self.origin, &offer, now);
        let bytes = partial.as_ref().map_or(0, |p| p.bytes);
        if device.free_bytes < 2 * size + RESERVE - bytes {
            return Err(SPACE.into());
        }
        let retained = partial.as_ref().map(|p| p.operation);
        store.cleanup_except(None, retained);
        let mut pending = Incomplete(store.part(retained.unwrap_or(signal.id)));
        let mut stage = store.stage(self.origin, &offer, signal.id, now, partial)?;
        if let Err(error) = self
            .transfer(network, signal, &offer.selected.apk, &mut stage)
            .await
        {
            signal.cancel.check()?;
            let blocked = self.blocked_until.load(Ordering::Relaxed) > self.clock.now();
            if (1..size).contains(&stage.bytes())
                && (matches!(error.as_str(), OFFLINE | TEMPORARY) || blocked)
            {
                stage.checkpoint()?;
                pending.0.clear();
                if !blocked {
                    return Ok(State::Paused(offer, stage.bytes()));
                }
            }
            return Err(error);
        }
        signal.send(Event::Verifying);
        signal.cancel.check()?;
        stage.finish()?;
        let apk = store.apk(signal.id);
        fs::rename(&pending.0, &apk).map_err(|_| STORAGE)?;
        pending.0 = apk;
        offer.verify_package(self.platform.as_ref(), &pending.0, self.pin)?;
        signal.cancel.check()?;
        let ready = Ready {
            origin: self.origin.into(),
            operation: signal.id,
            at: self.clock.now(),
            offer: (*offer).clone(),
        };
        store.save_ready(&ready)?;
        pending.0.clear();
        store.cleanup(Some(signal.id));
        Ok(State::Ready(Arc::new(ready)))
    }

    fn install(
        &self,
        device: &Device,
        store: &Store,
        ready: &Ready,
        operation: u64,
    ) -> Result<State, String> {
        let apk = store.apk(ready.operation);
        let o = &ready.offer;
        if !store
            .load_ready(self.origin, self.clock.now())
            .is_some_and(|r| r.operation == ready.operation && r.offer.manifest == o.manifest)
            || !o.eligible(device, self.package, self.pin)
            || verify_file(&apk, o).is_err()
            || o.verify_package(self.platform.as_ref(), &apk, self.pin)
                .is_err()
        {
            store.cleanup(None);
            return Err(INVALID.into());
        }
        if device.free_bytes < o.manifest.size_bytes + RESERVE {
            return Err(SPACE.into());
        }
        if !self.platform.can_install()? {
            return Ok(State::Access(Arc::new(ready.clone())));
        }
        self.platform
            .install(&apk, &o.manifest, operation)
            .inspect_err(|error| {
                // Android перечитывает файл при копировании в PackageInstaller.Session.
                // При изменении файла не сохраняем его даже для ручного повтора.
                if error == INVALID {
                    store.cleanup(None);
                }
            })?;
        Ok(State::Awaiting)
    }
}

pub(crate) fn next_id() -> u64 {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    // Уникален в процессе даже при переводе часов. Не зависит от имени файла в сети.
    let micros = std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_micros() as u64;
    let old = SEQUENCE
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
            Some(micros.max(v + 1))
        })
        .unwrap();
    micros.max(old + 1)
}
