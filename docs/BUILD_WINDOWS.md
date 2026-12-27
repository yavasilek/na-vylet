# Сборка «На вылет» в Windows

Команды выполняются из корня проекта в PowerShell 7.2 или новее.
Папка Android содержит Gradle Wrapper. На телефоне рабочие скрипты и JDK не нужны.

## Инструменты

| Компонент | Версия |
| --- | --- |
| Rust для Windows x64 MSVC | 1.101.0, компоненты rustfmt и Clippy |
| Нативные зависимости | MSVC Build Tools, Windows SDK, цель aarch64-linux-android |
| Bevy, android-activity, GameActivity | 0.20.1, 0.6.2, 4.4.0 |
| cargo-ndk | 4.1.2 |
| JDK | 21 |
| Android SDK, Build Tools, NDK | API 36, 36.0.0, 28.2.13676358 |
| Android Gradle Plugin, Gradle | 8.13.2, 8.13 |
| Целевой ABI | arm64-v8a |
| Версия Android по манифесту | minSdk 26, targetSdk 36 |

На новой машине установите Rust через rustup, C++ Build Tools и Windows SDK.
Задайте JAVA_HOME и ANDROID_HOME. В Android SDK Manager выберите Android SDK Platform 36,
Build Tools 36.0.0, Platform Tools и NDK (Side by side) 28.2.13676358.
Соглашения SDK читает и принимает владелец. Установите плагины сборки.

~~~powershell
rustup toolchain install 1.101.0 --profile minimal --component rustfmt,clippy --target aarch64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
pwsh -File .\scripts\Doctor.ps1
pwsh -File .\scripts\Test-Jni.ps1
~~~

В локальной рабочей папке скрипты также распознают переносимые инструменты
в .local/jdk, .local/sdk, .local/rustup и .local/cargo. Они остаются вне Git.
Проверка среды ничего не устанавливает на телефон. Для новых сборок нужен интернет
на ПК до заполнения кэшей Cargo и Gradle. Хеши Wrapper и дистрибутива проверяются
по [контрольным суммам Gradle](https://gradle.org/release-checksums/).
Test-Jni запускает реальный мост Rust на JVM компьютера с тестовой Activity,
проверяет повторные вызовы из рабочего потока, восстановление после исключения,
размеры безопасных полей экрана, кнопку «Назад», ID операции, коды версий и хеш
потока для установки. Проверка PackageInstaller на телефоне выполняется отдельно.

## Сборка для установки вручную

~~~powershell
pwsh -File .\scripts\Build-Android.ps1 -Variant Debug
~~~

Команда собирает нативную библиотеку с Cargo.lock, затем упаковывает и проверяет APK.
Каждому варианту соответствует отдельная папка android/app/src/<вариант>/jniLibs.
Запуск одного Gradle без Cargo может упаковать устаревшую библиотеку.
Результат находится в dist, имя оканчивается на -debug-arm64-v8a.apk.
Вариант «На вылет DEV» имеет ID com.yavasilek.navylet.debug и отладочную подпись.
Он не устанавливает обновления основной линии.

Перед установкой убедитесь, что телефон поддерживает Vulkan, arm64-v8a и API 26 или выше.
На уже подключённом тестовом телефоне можно проверить это так.

~~~powershell
. .\scripts\Android-Environment.ps1
$tools = Initialize-NaVyletAndroid
& $tools.Adb devices
& $tools.Adb shell getprop ro.product.cpu.abilist
& $tools.Adb shell getprop ro.build.version.sdk
~~~

Скопируйте нужный APK на телефон и откройте его в системном файловом менеджере.
Подтвердите установку только своего проверенного пакета. При запрете Android
остановитесь. Минимальный API из манифеста не подтверждает работу графики на конкретном GPU.
Фактические проверки запуска и работы на устройстве отмечаются в отчёте проекта.

## Контрольные версии и локальная лента

Проверка обновления выполняется в отдельной установке com.yavasilek.navylet.e2e.
Оба APK используют один тестовый сертификат. Они собраны с профилем Cargo dev
и флагом debuggable=false в Android. Флаг e2e ограничивает источник адресом
https://localhost и закрепляет отдельный корневой сертификат только в тестовой сборке.
Тестовая лента слушает только локальный интерфейс. Системное хранилище доверия
на компьютере и телефоне не меняется.

~~~powershell
pwsh -File .\scripts\Build-Android.ps1 -Variant E2e -TestVersion 0.1.0
pwsh -File .\scripts\Build-Android.ps1 -Variant E2e -TestVersion 0.1.1
pwsh -File .\scripts\Start-TestFeed.ps1 -SelfTest
pwsh -File .\scripts\Start-TestFeed.ps1 -RustCheck
~~~

На первом запуске Windows создаёт локальный PKCS12 для подписи APK и отдельную
пару для HTTPS. Пароль защищён DPAPI текущего пользователя. Весь набор находится
в .local/android-home/keys. Не отправляйте его в репозиторий и не заменяйте
во время проверки. Оба файла в dist должны иметь одинаковый SIGNER_SHA256.

SelfTest проверяет сертификат TLS, запрос latest, условный ответ 304 и байты
вложений, в том числе реального подписанного APK. RustCheck требует свободный
порт 443 на 127.0.0.1, запускает тот же загрузчик Rust на ПК и сверяет полученный
файл. Сведения PackageManager в этом тесте синтетические. Установщик телефона
проверяется отдельно.

1. Установите только dist/NaVylet-v0.1.0-e2e-arm64-v8a.apk. Создайте разные результаты,
   награды и настройки в двух профилях. Запишите различия и активный профиль.
2. Запустите в первом окне PowerShell команду ниже и оставьте её работать.

~~~powershell
pwsh -File .\scripts\Start-TestFeed.ps1
~~~

3. Во втором окне с одним подключённым тестовым телефоном настройте туннель
   исключительно для тестовой ленты. ADB передаёт трафик, сам пакет устанавливает Android.

~~~powershell
. .\scripts\Android-Environment.ps1
$tools = Initialize-NaVyletAndroid
& $tools.Adb reverse --no-rebind tcp:443 tcp:8443
~~~

4. На телефоне откройте «Настройки». Удерживайте «Родителям» две секунды.
   Подтвердите вход, нажмите «Проверить обновления». Убедитесь, что видны 0.1.1,
   изменения и размер. Попробуйте «Позже», повторите проверку, выберите «Скачать».
5. После проверки пакета выберите «Установить». Если нужно, откройте настройки
   источника. После возврата нажмите «Установить» ещё раз. Проверьте отмену Android
   и новую попытку. Подтверждение выполняет системное окно. Когда игра закрылась,
   запустите её снова.
6. Проверьте код 2, оба профиля и активный слот, вторую трассу и смену стороны.
   Выполните повторную проверку обновления. Закройте сервер сочетанием Ctrl+C,
   уберите только созданный ранее туннель и отдельно проверьте холодный запуск
   в авиарежиме.

~~~powershell
& $tools.Adb shell dumpsys package com.yavasilek.navylet.e2e | Select-String 'versionCode|versionName'
& $tools.Adb reverse --remove tcp:443
~~~

Если порт занят, туннель запрещён устройством или подписи различаются, остановите
тест. Не меняйте доверие TLS и не удаляйте сохранения. Установка второй версии
командой adb install не подтверждает сценарий обновления через игру.

## Основной канал

Для com.yavasilek.navylet требуется открытый SHA-256 постоянного сертификата
в переменной NAVYLET_SIGNER_SHA256. Сборка Release оставляет неподписанный
android/app/build/outputs/apk/release/app-release-unsigned.apk. Подпись и проверка
готового APK описаны в [инструкции выпуска](RELEASE.md). Не публикуйте тестовые
пакеты, файлы подписи и неподписанные сборки.

~~~powershell
pwsh -File .\scripts\Build-Android.ps1 -Variant Release
~~~

Test-Android.ps1 проверяет скомпонованный манифест внутри APK, совпадение файлов
из assets, пакет, версию, ABI, экспорт JNI и разрешения. Для подписанного файла
проверяется единственный сертификат через apksigner. Выравнивание ZIP и сегментов
ELF проверяется по [инструкции Android для страниц 16 КиБ](https://developer.android.com/guide/practices/page-sizes).
Для подтверждения установки применяются системные [параметры сессии](https://developer.android.com/reference/android/content/pm/PackageInstaller.SessionParams)
и [результат commit](https://developer.android.com/reference/android/content/pm/PackageInstaller.Session).
