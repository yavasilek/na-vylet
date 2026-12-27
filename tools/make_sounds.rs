//! Optional offline rebuild of original, non-musical arcade sounds.
//! Run from the repository root with rustc --edition=2024 tools/make_sounds.rs.
use std::{f32::consts::TAU, fs, io::Result};

fn main() -> Result<()> {
    let rate = 24000u32;
    let mut state = 51u32;
    fs::create_dir_all("assets/audio")?;
    for (name, duration, base, end, noise, volume) in [
        ("start", 0.20, 420., 1210., 0.017, 0.29),
        ("warn", 0.12, 920., 680., 0.020, 0.34),
        ("step", 0.058, 165., 48., 0.19, 0.10),
        ("swoosh", 0.29, 370., 60., 0.89, 0.23),
        ("tile", 0.094, 840., 404., 0.055, 0.19),
        ("pass", 0.295, 285., 1650., 0.019, 0.24),
        ("win", 0.59, 310., 1970., 0.11, 0.29),
        ("drop", 0.31, 342., 61., 0.09, 0.21),
    ] {
        let count = (duration * rate as f32) as u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + 2 * count).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(rate.to_le_bytes());
        wav.extend((rate * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((2 * count).to_le_bytes());
        let mut phase = 0f32;
        let mut filtered = 0f32;
        for j in 0..count {
            let f = j as f32 / count as f32;
            let env = (f * 24.).min(1.) * (1. - f).powf(1.5);
            phase += TAU * (base + (end - base) * f.sqrt()) / rate as f32;
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            filtered = 0.52 * filtered + 0.48 * (2. * state as f32 / u32::MAX as f32 - 1.);
            let s = (1. - noise) * (phase.sin() + 0.16 * (2.024 * phase).sin()) + noise * filtered;
            wav.extend(((s * env * volume * 32767.) as i16).to_le_bytes());
        }
        fs::write(format!("assets/audio/{name}.wav"), wav)?;
    }
    Ok(())
}
