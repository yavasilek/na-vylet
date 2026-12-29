use crate::service::{CANCELLED, Cancellation, Event, Job, Service, Signal, State, next_id};
use crate::{Device, InstallStatus, Manifest, Package, Platform, STABLE_PACKAGE};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Check,
    Download,
    Install,
    Settings,
    Refresh,
    Cancel,
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub title: String,
    pub text: String,
    pub actions: Vec<(Action, &'static str)>,
}

struct Active {
    id: u64,
    cancel: Arc<Cancellation>,
    network: bool,
}

/// Единственный контроллер на приложение. Не пересоздавать при смене сцены.
pub struct Updater {
    pub(crate) service: Arc<Service>,
    sender: mpsc::Sender<(u64, Event)>,
    inbox: Mutex<mpsc::Receiver<(u64, Event)>>,
    active: Option<Active>,
    pub(crate) state: State,
    version: String,
    checked: Option<u64>,
    returned: bool,
    opening_settings: bool,
}

impl Updater {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self::with_service(Service::new(platform))
    }

    pub(crate) fn with_service(service: Service) -> Self {
        let (sender, receiver) = mpsc::channel();
        let mut this = Self {
            service: Arc::new(service),
            sender,
            inbox: Mutex::new(receiver),
            active: None,
            state: State::Idle,
            version: current_version().0,
            checked: None,
            returned: false,
            opening_settings: false,
        };
        this.start(Job::Refresh {
            after_settings: false,
        });
        this
    }

    pub fn desktop() -> Self {
        Self::new(Arc::new(Desktop))
    }

    fn start(&mut self, job: Job) {
        if self.active.is_some() {
            return;
        }
        let id = next_id();
        let cancel = Arc::new(Cancellation::default());
        self.active = Some(Active {
            id,
            cancel: cancel.clone(),
            network: matches!(job, Job::Check | Job::Download(_)),
        });
        // Keep the saved amount visible while rehashing a partial APK.
        // The worker corrects it if the file vanished or the server sends 200.
        let saved = match (&self.state, &job) {
            (State::Paused(current, bytes), Job::Download(offer))
                if Arc::ptr_eq(current, offer) =>
            {
                *bytes
            }
            _ => 0,
        };
        let signal = Signal {
            id,
            saved,
            cancel,
            sender: self.sender.clone(),
        };
        self.state = match &job {
            Job::Check => State::Checking,
            Job::Download(o) => State::Downloading(saved, o.manifest.size_bytes),
            Job::Install(_) => State::Verifying,
            Job::Settings(_) => {
                self.opening_settings = true;
                State::Verifying
            }
            Job::Refresh { .. } => State::Verifying,
        };
        let service = self.service.clone();
        let result = std::thread::Builder::new()
            .name("navylet-updater".into())
            .spawn(move || {
                // The worker owns the foreground service. Android can suspend
                // rendering for the entire transfer, including verification.
                let download = matches!(job, Job::Download(_));
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if let Job::Download(ref offer) = job {
                        service
                            .platform
                            .download_progress(id, 0, offer.manifest.size_bytes);
                        if saved != 0 {
                            service.platform.download_progress(
                                id,
                                saved,
                                offer.manifest.size_bytes,
                            );
                        }
                    }
                    service.execute(job, &signal)
                }))
                .unwrap_or_else(|_| Err("Не удалось завершить проверку".into()));
                if download {
                    service.platform.download_finished(id);
                }
                signal.send(Event::Finished(result));
            });
        if result.is_err() {
            self.active = None;
            self.state = State::Error("Не удалось начать проверку".into());
        }
    }

    pub fn poll(&mut self) {
        if let Ok(inbox) = self.inbox.lock() {
            while let Ok((id, event)) = inbox.try_recv() {
                let Some(active) = &self.active else { continue };
                if active.id != id {
                    continue;
                }
                match event {
                    Event::Info(name, checked) => {
                        self.version = name;
                        self.checked = checked;
                    }
                    Event::Progress(done, total) if !active.cancel.requested() => {
                        self.state = State::Downloading(done, total)
                    }
                    Event::Verifying if !active.cancel.requested() => self.state = State::Verifying,
                    Event::Finished(result) => {
                        if result.is_err() {
                            self.opening_settings = false;
                        }
                        self.state = if active.cancel.requested() {
                            State::Message(CANCELLED.into())
                        } else {
                            result.unwrap_or_else(State::Error)
                        };
                        self.active = None;
                    }
                    _ => {}
                }
            }
        }
        if self.returned && self.active.is_none() {
            self.returned = false;
            self.resume();
        }
    }

    pub fn enter(&mut self) {
        self.poll();
        if matches!(self.state, State::Idle) {
            self.start(Job::Refresh {
                after_settings: false,
            });
        }
    }

    pub fn progress(&self) -> Option<u8> {
        if let State::Downloading(done, total) = self.state {
            Some((done.saturating_mul(100) / total.max(1)).min(100) as u8)
        } else {
            None
        }
    }

    /// Notification settings are optional and never take over the download job.
    pub fn notification_settings(&self) {
        if self.progress().is_some() {
            let platform = self.service.platform.clone();
            let _ = std::thread::Builder::new()
                .name("navylet-notifications".into())
                .spawn(move || platform.notification_settings());
        }
    }

    pub fn status_label(&self) -> Option<String> {
        match self.state {
            State::Downloading(..) => self.progress().map(|p| format!("Загрузка  {p}%")),
            State::Paused(..) => Some("Докачать обновление".into()),
            State::Ready(_) | State::Access(_) => Some("Обновление готово".into()),
            _ => None,
        }
    }

    pub fn resume(&mut self) {
        if self.active.is_some() {
            self.returned = true;
        } else if self.opening_settings || matches!(self.state, State::Awaiting) {
            let after_settings = std::mem::take(&mut self.opening_settings);
            self.start(Job::Refresh { after_settings });
        }
    }

    pub fn save_failed(&mut self) {
        if self.active.is_none() {
            self.state = State::Error("Прогресс не записан. Установка остановлена".into());
        }
    }

    /// Перед Install вызывающая игра обязана сохранить оба профиля.
    pub fn act(&mut self, action: Action) {
        self.poll();
        if let Some(active) = &self.active {
            if active.network
                && action == Action::Cancel
                && matches!(self.state, State::Downloading(..) | State::Checking)
            {
                active.cancel.stop();
            }
            return;
        }
        if !self.view().actions.iter().any(|(a, _)| *a == action) {
            return;
        }
        match (action, &self.state) {
            (Action::Check, _) => self.start(Job::Check),
            (Action::Download, State::Offer(o) | State::Paused(o, _)) => {
                self.start(Job::Download(o.clone()))
            }
            (Action::Install, State::Ready(r)) => self.start(Job::Install(r.clone())),
            (Action::Settings, State::Access(r)) => self.start(Job::Settings(r.clone())),
            (Action::Refresh, _) => self.start(Job::Refresh {
                after_settings: false,
            }),
            (Action::Later | Action::Cancel, _) => {
                self.state = State::Idle;
                self.opening_settings = false;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> View {
        use Action::*;
        let check = (Check, "Проверить обновления");
        let cancel = (Cancel, "Отмена");
        let later = (Later, "Позже");
        let (title, text, actions) = match &self.state {
            State::Idle => (
                "Обновление".into(),
                format!("Установлена версия {}\n{}", self.version, check_date(self.checked)),
                vec![check],
            ),
            State::Checking => (
                "Проверяем выпуск".into(),
                "Получаем описание версии".into(),
                vec![cancel],
            ),
            State::Offer(o) => {
                let m = &o.manifest;
                (
                    format!("Доступна {}", m.version_name),
                    format!(
                        "Размер файла   {} МиБ\nПрогресс сохранится. При установке игра закроется.\n{}",
                        format!("{:.2}", mib(m.size_bytes)).replace('.', ","),
                        m.notes_ru.join("\n")
                    ),
                    vec![(Download, "Скачать"), later],
                )
            }
            State::Paused(o, done) => (
                "Загрузка прервана".into(),
                format!("Версия {}\nСохранено {}\nПроверьте интернет и продолжите загрузку.", o.manifest.version_name, transfer_size(*done, o.manifest.size_bytes)),
                vec![(Download, "Продолжить загрузку"), check],
            ),
            State::Downloading(done, total) => (
                format!("Загрузка   {}%", self.progress().unwrap_or(0)),
                format!("{}\n\nМожно играть или свернуть игру.\nЗагрузка продолжится в фоне.\nДля установки вернитесь сюда.", transfer_size(*done, *total)),
                vec![(Cancel,"Отменить загрузку")],
            ),
            State::Verifying => (
                "Проверяем обновление".into(),
                "Подождите немного".into(),
                vec![],
            ),
            State::Ready(r) => (
                format!("Версия {} готова", r.offer.manifest.version_name),
                "Игра сохранит прогресс и закроется при установке".into(),
                vec![(Install, "Установить"), later],
            ),
            State::Access(_) => (
                "Нужен доступ".into(),
                "Разрешите «На вылет» установку из этого источника. Вернитесь и снова выберите «Установить».".into(),
                vec![(Settings, "Открыть настройки"), cancel],
            ),
            State::Awaiting => (
                "Подтверждение Android".into(),
                "Завершите установку в системном окне".into(),
                vec![(Refresh, "Обновить статус")],
            ),
            State::Message(text) => (
                format!("Установлена версия {}", self.version),
                format!("{text}\n{}", check_date(self.checked)),
                if self.service.disabled { vec![] } else { vec![check] },
            ),
            State::Error(text) => (
                "Проверка остановлена".into(),
                text.clone(),
                vec![check, (Refresh, "Статус установки")],
            ),
        };
        View {
            title,
            text,
            actions,
        }
    }
}

fn transfer_size(done: u64, total: u64) -> String {
    format!("{:.2} из {:.2} МиБ", mib(done), mib(total)).replace('.', ",")
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn check_date(when: Option<u64>) -> String {
    let Some(seconds) = when.filter(|v| *v <= 253_402_300_799) else {
        return "Проверок ещё не было".into();
    };
    let date = httpdate::fmt_http_date(UNIX_EPOCH + Duration::from_secs(seconds));
    let parts: Vec<_> = date.split_whitespace().collect();
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| *m == parts[2])
    .unwrap_or_default()
        + 1;
    format!(
        "Последняя проверка {}.{:02}.{} {} UTC",
        parts[1],
        month,
        parts[3],
        &parts[4][..5]
    )
}

fn current_version() -> (String, u64) {
    #[cfg(feature = "e2e")]
    match option_env!("NAVYLET_TEST_VERSION") {
        Some("0.1.0") => return ("0.1.0".into(), 1),
        Some("0.1.1") => return ("0.1.1".into(), 2),
        _ => {}
    }
    let props = include_str!("../../../version.properties");
    let get = |name: &str| {
        props
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .unwrap_or_default()
            .trim()
    };
    (
        get("VERSION_NAME=").into(),
        get("VERSION_CODE=").parse().unwrap_or_default(),
    )
}

struct Desktop;

fn unsupported<T>() -> Result<T, String> {
    Err("Установка APK доступна только в Android".into())
}

impl Platform for Desktop {
    fn device(&self) -> Result<Device, String> {
        let root = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
            .ok_or("Нет каталога для кэша")?
            .join("NaVylet");
        let (version_name, version_code) = current_version();
        Ok(Device {
            installed: Package {
                package: STABLE_PACKAGE.into(),
                version_name,
                version_code,
                min_sdk: 0,
                debuggable: false,
                signers: vec![],
                has_library: false,
            },
            api: 0,
            abis: vec![],
            free_bytes: 0,
            cache_dir: root.clone(),
            files_dir: root,
        })
    }
    fn inspect(&self, _: &Path) -> Result<Package, String> {
        unsupported()
    }
    fn can_install(&self) -> Result<bool, String> {
        unsupported()
    }
    fn settings(&self) -> Result<(), String> {
        unsupported()
    }
    fn install(&self, _: &Path, _: &Manifest, _: u64) -> Result<(), String> {
        unsupported()
    }
    fn status(&self) -> Result<InstallStatus, String> {
        Ok(InstallStatus::None)
    }
}
