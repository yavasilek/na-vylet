#![cfg(target_os = "android")]

use bevy::prelude::*;

mod platform;

#[bevy_main]
pub fn main() {
    let files = platform::files();
    let updates = updater::Updater::new(std::sync::Arc::new(platform::AndroidPlatform));
    game::run(
        Some(updates),
        files,
        Some(platform::vibrate),
        Some(platform::input),
    );
}
