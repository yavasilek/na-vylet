//! Host-only JNI integration test. It never participates in the APK build.
#[path = "../src/platform.rs"]
mod platform;

use jni::sys::{JNIEnv, jclass, jint};
use std::path::Path;
use updater::{InstallStatus, Manifest, Platform};

fn exercise_worker() {
    let android = platform::AndroidPlatform;
    assert_eq!(platform::input(), (true, [4, 79, 0, 27]));
    assert_eq!(platform::input(), (false, [4, 79, 0, 27]));
    // First call deliberately throws Java IllegalStateException.
    assert_eq!(platform::files(), None);
    assert_eq!(platform::files().unwrap(), Path::new("/тест/слоты"));
    let device = android.device().unwrap();
    assert_eq!(device.api, 36);
    assert_eq!(device.installed.version_code, 1);
    assert_eq!(device.free_bytes, 9_000_000_000);
    let path = Path::new("/тест/кэш/payload-17.apk");
    assert_eq!(android.inspect(path).unwrap().version_code, 2);
    assert!(!android.can_install().unwrap());
    assert_eq!(android.settings().unwrap_err(), "Доступ запрещён");
    assert_eq!(android.status().unwrap(), InstallStatus::None);
    let manifest: Manifest = serde_json::from_str(include_str!(
        "../../../update/fixtures/release.example.json"
    ))
    .unwrap();
    let operation = u64::MAX;
    let total = manifest.size_bytes;
    android.download_progress(operation, 0, total);
    android.download_progress(operation, total / 2, total);
    android.notification_settings();
    // A retry after a network interruption retains its operation ID.
    android.download_progress(operation, 0, total);
    android.download_finished(operation - 1);
    android.download_progress(operation, total, total);
    android.download_finished(operation);
    android.install(path, &manifest, u64::MAX).unwrap();
    assert_eq!(android.status().unwrap(), InstallStatus::Pending);
    assert_eq!(
        android.status().unwrap(),
        InstallStatus::Failed("Установка отменена".into())
    );
    assert_eq!(android.status().unwrap(), InstallStatus::Installed);
    for _ in 0..2048 {
        platform::vibrate();
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_yavasilek_navylet_MainActivity_nativeProbe(
    _: *mut JNIEnv,
    _: jclass,
) -> jint {
    i32::from(std::thread::spawn(exercise_worker).join().is_ok())
}
