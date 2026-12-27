use rules::{ArenaId, Difficulty, PlayKind, RoundOutcome, Session};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Look {
    pub color_index: u8,
    pub stripe: bool,
    pub suit: bool,
    pub trail: bool,
    pub visor: bool,
}
impl Look {
    // Stable order: saved profiles store an index, not an arbitrary material.
    pub const COLORS: [(u32, &'static str); 7] = [
        (0xffde04, "Жёлтый"),
        (0xff7612, "Оранжевый"),
        (0xff2445, "Красный"),
        (0xff42c0, "Розовый"),
        (0xa155ff, "Фиолетовый"),
        (0x209aff, "Синий"),
        (0x1be87e, "Зелёный"),
    ];
    pub fn selected(&self) -> usize {
        let i = self.color_index as usize;
        if i < Self::COLORS.len() { i } else { 0 }
    }
    pub fn player_color(&self) -> u32 {
        Self::COLORS[self.selected()].0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundMode {
    Off,
    Finish,
    All,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Slot {
    pub level: Difficulty,
    pub sound: bool,
    // Keep the existing sound switch. Neither new option inherits the old
    // default-on vibration for hint changes.
    pub race_sounds: bool,
    pub finish_vibration: bool,
    pub contrast: bool,
    pub calm: bool,
    pub left: bool,
    pub eco: bool,
    pub shuffle: bool,
    pub played_tournament: bool,
    pub look: Look,
    pub cups: u32,
    pub best: BTreeMap<String, u32>,
    pub defeats: [u8; 8],
    pub ghosts: BTreeMap<String, rules::Ghost>,
    pub last_result: u64,
    pub last_cup: u64,
}
impl Default for Slot {
    fn default() -> Self {
        Self {
            level: Difficulty::Rookie,
            sound: true,
            race_sounds: false,
            finish_vibration: false,
            contrast: false,
            calm: false,
            left: false,
            eco: false,
            shuffle: false,
            played_tournament: false,
            look: Look::default(),
            cups: 0,
            best: BTreeMap::new(),
            ghosts: BTreeMap::new(),
            defeats: [0; 8],
            last_result: 0,
            last_cup: 0,
        }
    }
}
impl Slot {
    pub fn can_shuffle(&self) -> bool {
        self.shuffle && (self.played_tournament || self.cups > 0 || self.last_cup > 0)
    }
    pub fn sound_mode(&self) -> SoundMode {
        match (self.sound, self.race_sounds) {
            (false, _) => SoundMode::Off,
            (true, false) => SoundMode::Finish,
            (true, true) => SoundMode::All,
        }
    }
    pub fn set_sound(&mut self, mode: SoundMode) {
        self.sound = mode != SoundMode::Off;
        self.race_sounds = mode == SoundMode::All;
    }
    pub fn won(&self, arena: ArenaId) -> bool {
        self.best
            .keys()
            .any(|key| key.split('/').next() == Some(arena.id()))
    }
    pub fn medals(&self) -> usize {
        ArenaId::ALL.into_iter().filter(|a| self.won(*a)).count()
    }
    pub fn unlocked(&self) -> Look {
        Look {
            color_index: self.look.color_index,
            stripe: self.won(ArenaId::LavaRise),
            suit: self.medals() >= 3,
            trail: self.cups > 0,
            visor: self.medals() == 8,
        }
    }
    pub fn record_key(&self, arena: ArenaId, assisted: bool) -> String {
        Self::record_key_for(arena, self.level, assisted)
    }
    fn record_key_for(arena: ArenaId, level: Difficulty, assisted: bool) -> String {
        format!(
            "{}/{}/{}",
            arena.id(),
            if level == Difficulty::Rookie {
                "start"
            } else {
                "pro"
            },
            if assisted { "help" } else { "normal" }
        )
    }
    pub fn best_ticks(&self, arena: ArenaId, level: Difficulty, assisted: bool) -> Option<u32> {
        self.best
            .get(&Self::record_key_for(arena, level, assisted))
            .copied()
            .filter(|&ticks| ticks > 0)
    }
    pub fn record(&mut self, s: &Session, id: u64, tournament_id: u64, full: bool) {
        if id <= self.last_result || s.outcome == RoundOutcome::Running {
            return;
        }
        self.last_result = id;
        self.played_tournament |= s.kind == PlayKind::Tournament;
        let i = s.arena as usize;
        if matches!(s.outcome, RoundOutcome::Lost(_) | RoundOutcome::Nobody) {
            self.defeats[i] = self.defeats[i].saturating_add(1);
            return;
        }
        if matches!(s.outcome, RoundOutcome::Rematch) {
            return;
        }
        self.defeats[i] = 0;
        let key = self.record_key(s.arena, s.assistance);
        let ticks = s.runners[0].finish_tick.unwrap_or(s.tick);
        if let Some(ghost) = s.ghost() {
            let record = format!("{key}/{}", ghost.variant);
            if self
                .ghosts
                .get(&record)
                .is_none_or(|old| old.ticks > ghost.ticks)
            {
                self.ghosts.insert(record, ghost);
            }
        }
        self.best
            .entry(key)
            .and_modify(|r| *r = (*r).min(ticks))
            .or_insert(ticks);
        if full
            && s.outcome == RoundOutcome::Champion
            && s.kind == PlayKind::Tournament
            && tournament_id > self.last_cup
        {
            self.cups = self.cups.saturating_add(1);
            self.last_cup = tournament_id;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Data {
    pub schema: u32,
    pub active: usize,
    pub slots: [Slot; 2],
    #[serde(default)]
    pub serial: u64,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            schema: 2,
            active: 0,
            slots: [
                Slot::default(),
                Slot {
                    level: Difficulty::Pro,
                    ..Default::default()
                },
            ],
            serial: 0,
        }
    }
}

pub struct Store {
    pub data: Data,
    pub folder: PathBuf,
    pub warning: Option<String>,
    pub schema: u32,
    locked: bool,
}

enum Read {
    Valid(Box<Data>),
    Newer,
    Damaged,
    Missing,
    Unreadable,
}

fn read(path: &Path, schema: u32) -> Read {
    match fs::read(path) {
        Ok(bytes) => {
            let Ok(raw) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                return Read::Damaged;
            };
            let Some(version) = raw.get("schema").and_then(|v| v.as_u64()) else {
                return Read::Damaged;
            };
            if version > schema as u64 {
                return Read::Newer;
            }
            let Ok(mut d) = serde_json::from_value::<Data>(raw) else {
                return Read::Damaged;
            };
            if d.active >= 2 || d.schema < 1 {
                return Read::Damaged;
            }
            if d.schema == 1 && schema == 2 {
                for slot in &mut d.slots {
                    slot.left = false;
                }
                d.schema = 2;
            }
            for slot in &d.slots {
                d.serial = d.serial.max(slot.last_result).max(slot.last_cup);
            }
            Read::Valid(Box::new(d))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Read::Missing,
        Err(_) => Read::Unreadable,
    }
}

fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

impl Store {
    pub fn load(folder: PathBuf, schema: u32) -> Self {
        let mut store = Self {
            data: Data {
                schema,
                ..Data::default()
            },
            folder,
            warning: None,
            schema,
            locked: false,
        };
        let main = store.folder.join("profiles.json");
        let backup = store.folder.join("profiles.bak");
        let first = read(&main, schema);
        match first {
            Read::Valid(data) => store.data = *data,
            Read::Newer | Read::Unreadable => store.block(),
            Read::Damaged | Read::Missing => {
                if matches!(first, Read::Damaged) {
                    let copy = || -> io::Result<()> {
                        let mut temp = NamedTempFile::with_prefix_in("damaged-", &store.folder)?;
                        temp.write_all(&fs::read(&main)?)?;
                        temp.as_file().sync_all()?;
                        temp.keep().map_err(|e| e.error)?;
                        Ok(())
                    };
                    if copy().is_err() {
                        store.block();
                        return store;
                    }
                }
                match read(&backup, schema) {
                    Read::Valid(data) => {
                        store.data = *data;
                        store.warning = Some("Загружена резервная копия".into());
                    }
                    Read::Missing if matches!(first, Read::Missing) => {}
                    _ => store.block(),
                }
            }
        }
        store
    }
    fn block(&mut self) {
        self.locked = true;
        self.warning = Some("Сохранение недоступно. Данные защищены".into());
    }
    pub fn slot(&self) -> &Slot {
        &self.data.slots[self.data.active]
    }
    pub fn edit(&mut self) -> &mut Slot {
        &mut self.data.slots[self.data.active]
    }
    pub fn save(&mut self) -> bool {
        let run = || -> io::Result<()> {
            if self.locked {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            fs::create_dir_all(&self.folder)?;
            let path = self.folder.join("profiles.json");
            let backup = self.folder.join("profiles.bak");
            let bytes = serde_json::to_vec_pretty(&self.data)?;
            match read(&path, self.schema) {
                Read::Valid(_) => atomic(&backup, &fs::read(&path)?)?,
                Read::Missing => {
                    if !backup.exists() {
                        atomic(&backup, &bytes)?;
                    }
                }
                Read::Damaged if matches!(read(&backup, self.schema), Read::Valid(_)) => {}
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
            atomic(&path, &bytes)
        };
        if run().is_err() {
            self.warning = Some("Запись недоступна. Данные защищены".into());
            false
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records_are_specific_to_the_profile_arena_level_and_help() {
        let mut data = Data::default();
        let slot = &mut data.slots[0];
        for (key, ticks) in [
            ("lava_rise/start/normal", 2197),
            ("lava_rise/start/help", 2160),
            ("lava_rise/pro/normal", 1944),
            ("lava_rise/pro/help", 1920),
            ("memory_bridge/pro/help", 615),
            ("stop_go/start/normal", 0),
        ] {
            slot.best.insert(key.into(), ticks);
        }
        let before = data.clone();
        let [one, two] = &data.slots;
        for (level, assisted, expected) in [
            (Difficulty::Rookie, false, 2197),
            (Difficulty::Rookie, true, 2160),
            (Difficulty::Pro, false, 1944),
            (Difficulty::Pro, true, 1920),
        ] {
            assert_eq!(
                one.best_ticks(ArenaId::LavaRise, level, assisted),
                Some(expected)
            );
            assert_eq!(two.best_ticks(ArenaId::LavaRise, level, assisted), None);
        }
        assert_eq!(
            one.best_ticks(ArenaId::MemoryBridge, Difficulty::Pro, true),
            Some(615)
        );
        assert_eq!(
            one.best_ticks(ArenaId::MemoryBridge, Difficulty::Pro, false),
            None
        );
        assert_eq!(
            one.best_ticks(ArenaId::StopGo, Difficulty::Rookie, false),
            None
        );
        assert_eq!(data, before);
    }
    #[test]
    fn migration_preserves_two_profiles_and_selected_slot() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Store::load(dir.path().to_owned(), 1);
        a.edit().cups = 2;
        a.edit().best.insert("lava_rise/start/normal".into(), 2197);
        a.data.active = 1;
        a.edit().sound = false;
        a.edit().best.insert("lava_rise/pro/normal".into(), 1944);
        assert!(a.save());
        let mut b = Store::load(dir.path().to_owned(), 2);
        assert_eq!(b.data.schema, 2);
        assert_eq!(a.data.slots, b.data.slots);
        assert_eq!(b.data.active, 1);
        assert!(b.save());
        assert!(!Store::load(dir.path().to_owned(), 1).save());
    }
    #[test]
    fn damaged_copy_and_newer_version_are_not_lost() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = Store::load(dir.path().to_owned(), 2);
        a.edit().cups = 7;
        assert!(a.save());
        a.edit().cups = 9;
        assert!(a.save());
        let path = dir.path().join("profiles.json");
        fs::write(&path, "oops").unwrap();
        let mut b = Store::load(dir.path().to_owned(), 2);
        assert_eq!(b.slot().cups, 7);
        assert!(b.save());
        assert!(
            fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .any(|f| fs::read(f.path()).unwrap() == b"oops")
        );
        let future = br#"{"schema":99}"#;
        fs::write(&path, future).unwrap();
        assert!(!Store::load(dir.path().to_owned(), 2).save());
        assert_eq!(fs::read(path).unwrap(), future);
    }
    #[test]
    fn cup_once_and_never_for_training_or_qualifier() {
        let mut slot = Slot::default();
        let mut s = Session::tournament(Difficulty::Rookie, 42, false);
        s.outcome = RoundOutcome::Qualified;
        slot.record(&s, 1, 1, true);
        s.outcome = RoundOutcome::Champion;
        slot.record(&s, 2, 1, false);
        s.kind = PlayKind::Training;
        slot.record(&s, 3, 1, true);
        assert_eq!(slot.cups, 0);
        s.kind = PlayKind::Tournament;
        slot.record(&s, 4, 1, true);
        slot.record(&s, 4, 1, true);
        slot.record(&s, 5, 1, true);
        assert_eq!(slot.cups, 1);
    }
}
