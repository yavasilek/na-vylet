# Сторонние компоненты и ресурсы

## Ресурсы игры

| Файлы | Происхождение и условия |
| --- | --- |
| `assets/fonts/Exo2-ExtraBold.ttf`, `assets/fonts/Exo2-BlackItalic.ttf` | The Exo 2 Project Authors, 2013. Статические начертания из [Exo 2](https://github.com/google/fonts/tree/main/ofl/exo2) с осями wght 850 и 900. [SIL Open Font License 1.1](assets/fonts/OFL.txt), текст также включён в пакет. |
| `assets/levels/lava_rise_01.json`, `tools/check_lava.py`, `update/` | Предоставленные для проекта данные, проверка геометрии и тестовые примеры. Проверочный код и примеры обновления остаются вне приложения. |
| `assets/ui/*.png` | Кадры собственной сцены игры с ПК. Персонажи, стадион и объекты арены собираются программно в `crates/game/src/world.rs` и `stadium.rs`. |
| `assets/audio/*.wav` | Оригинальные короткие эффекты. Исходный генератор находится в `tools/make_sounds.rs`. Музыки и сторонних звуковых записей нет. |
| `assets/shaders/lava.wesl` и Android-значок | Собственные материалы проекта. |

## Сборка и библиотеки

- [Bevy 0.20.1](https://github.com/bevyengine/bevy/tree/v0.20.1) и компоненты рендера Bevy — авторы Bevy, MIT или Apache-2.0. Проверяйте точные версии всех Rust-пакетов в [Cargo.lock](Cargo.lock).
- [wgpu-hal 30.0.2](vendor/wgpu-hal/PATCH.md) — авторы wgpu, [MIT](vendor/wgpu-hal/LICENSE.MIT) или [Apache-2.0](vendor/wgpu-hal/LICENSE.APACHE). Включены исправления библиотечного кода для драйверов Vulkan.
- [android-activity](https://github.com/rust-mobile/android-activity), [jni-rs](https://github.com/jni-rs/jni-rs), [Serde](https://serde.rs/), [reqwest](https://github.com/seanmonstar/reqwest), [RustCrypto SHA-2](https://github.com/RustCrypto/hashes) — MIT или Apache-2.0. [Tokio](https://github.com/tokio-rs/tokio) распространяется на условиях MIT.
- Gradle Wrapper 8.13 в `android/gradle/wrapper`, AndroidX Games Activity 4.4.0, AppCompat 1.7.1, Activity 1.11.0, Window Java 1.5.1 и Android Gradle Plugin 8.13.2 — [Apache License 2.0](android/licenses/Apache-2.0.txt). Авторские права принадлежат соответствующим участникам Gradle и Android Open Source Project.
- Перечень Cargo с версиями, авторами и лицензиями для двух целей формирует `scripts/Dependency-Notices.ps1`. Перед распространением сверьте их с фактической сборкой и условиями транзитивных библиотек.

Лицензия на исходный код самой игры владельцем не назначена.
