//! Android owns the Java class for the lifetime of the process. Only cache the
//! class reference, never an Activity or a thread's JNIEnv.
use jni::{
    EnvUnowned, JValue, JavaVM, jni_sig, jni_str,
    objects::{Global, JClass, JString},
    sys::{JNIEnv, jclass, jint},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};
use updater::{Device, InstallStatus, Manifest, Package, Platform};

static BRIDGE: OnceLock<Global<JClass<'static>>> = OnceLock::new();
static BACK: AtomicBool = AtomicBool::new(false);
static INSETS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yavasilek_navylet_MainActivity_nativeBind<'a>(
    mut env: EnvUnowned<'a>,
    class: JClass<'a>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let _ = BRIDGE.set(env.new_global_ref(class)?);
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yavasilek_navylet_MainActivity_nativeBack(
    _: *mut JNIEnv,
    _: jclass,
) {
    BACK.store(true, Ordering::Release);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yavasilek_navylet_MainActivity_nativeInsets(
    _: *mut JNIEnv,
    _: jclass,
    left: jint,
    top: jint,
    right: jint,
    bottom: jint,
) {
    for (slot, value) in INSETS.iter().zip([left, top, right, bottom]) {
        slot.store(value.max(0) as u32, Ordering::Relaxed);
    }
}

pub fn input() -> (bool, [u32; 4]) {
    (
        BACK.swap(false, Ordering::AcqRel),
        std::array::from_fn(|i| INSETS[i].load(Ordering::Relaxed)),
    )
}

fn bridge(request: Value) -> Result<String, String> {
    const UNAVAILABLE: &str = "Служба Android недоступна.";
    let class = BRIDGE.get().ok_or(UNAVAILABLE)?;
    let vm = JavaVM::singleton().map_err(|_| UNAVAILABLE)?;
    let reply = vm
        .attach_current_thread(|env| -> jni::errors::Result<String> {
            env.with_local_frame(8, |env| {
                let request = JString::from_str(env, request.to_string())?;
                let result = env.call_static_method(
                    &**class,
                    jni_str!("bridge"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                    &[JValue::Object(&request)],
                );
                if result.is_err() && env.exception_check() {
                    env.exception_clear();
                }
                let reply = env.cast_local::<JString>(result?.l()?)?;
                Ok(reply.to_string())
            })
        })
        .map_err(|_| UNAVAILABLE)?;
    match reply.strip_prefix('!') {
        Some(error) => Err(error.to_owned()),
        None => Ok(reply),
    }
}

pub fn files() -> Option<PathBuf> {
    bridge(json!({"cmd": "files"})).ok().map(PathBuf::from)
}

pub fn vibrate() {
    let _ = bridge(json!({"cmd": "vibrate"}));
}

pub struct AndroidPlatform;

impl Platform for AndroidPlatform {
    fn download_progress(&self, operation: u64, done: u64, total: u64) {
        // Android may decline a foreground launch. The transfer remains
        // owned by the updater worker and can finish while the game is open.
        let _ = bridge(json!({
            "cmd": "download_progress", "op": operation.to_string(), "done": done, "total": total
        }));
    }

    fn download_finished(&self, operation: u64) {
        let _ = bridge(json!({"cmd": "download_finished", "op": operation.to_string()}));
    }

    fn notification_settings(&self) {
        let _ = bridge(json!({"cmd": "notification_settings"}));
    }

    fn device(&self) -> Result<Device, String> {
        serde_json::from_str(&bridge(json!({"cmd": "device"}))?)
            .map_err(|_| "Не удалось прочитать данные устройства.".into())
    }

    fn inspect(&self, apk: &Path) -> Result<Package, String> {
        serde_json::from_str(&bridge(json!({"cmd": "inspect", "path": apk}))?)
            .map_err(|_| "Не удалось проверить подпись пакета.".into())
    }

    fn can_install(&self) -> Result<bool, String> {
        bridge(json!({"cmd": "permission"}))?
            .parse()
            .map_err(|_| "Не удалось проверить доступ к установке.".to_owned())
    }

    fn settings(&self) -> Result<(), String> {
        bridge(json!({"cmd": "settings"})).map(|_| ())
    }

    fn install(&self, apk: &Path, manifest: &Manifest, operation_id: u64) -> Result<(), String> {
        bridge(json!({
            "cmd": "install", "path": apk, "size": manifest.size_bytes, "sha": manifest.sha256,
            "code": manifest.version_code, "package": manifest.application_id,
            "op": operation_id.to_string()
        }))
        .map(|_| ())
    }

    fn status(&self) -> Result<InstallStatus, String> {
        Ok(match bridge(json!({"cmd": "status"}))?.as_str() {
            "none" => InstallStatus::None,
            "pending" => InstallStatus::Pending,
            "installed" => InstallStatus::Installed,
            failure => InstallStatus::Failed(failure.to_owned()),
        })
    }
}
