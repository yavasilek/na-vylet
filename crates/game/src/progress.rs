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

// Both profile schemas use ArenaId as an array index. New arenas go at the end.
const PREVIOUS_ARENA_COUNTS: &[usize] = &[8, 10, 12, 14, 16, 18, 20, 22, 24, 26];
const ARENA_COUNT: usize = ArenaId::ALL.len();

fn known_counts(len: usize) -> bool {
    len == ARENA_COUNT || PREVIOUS_ARENA_COUNTS.contains(&len)
}

fn read_defeats<'de, D: serde::Deserializer<'de>>(de: D) -> Result<[u8; ARENA_COUNT], D::Error> {
    let saved = Vec::<u8>::deserialize(de)?;
    if !known_counts(saved.len()) {
        return Err(serde::de::Error::custom("unknown number of arena counters"));
    }
    let mut counts = [0; ARENA_COUNT];
    counts[..saved.len()].copy_from_slice(&saved);
    Ok(counts)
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
    #[serde(default, deserialize_with = "read_defeats")]
    pub defeats: [u8; ARENA_COUNT],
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
            defeats: [0; ARENA_COUNT],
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
        let medals = self.medals();
        Look {
            color_index: self.look.color_index,
            stripe: self.won(ArenaId::LavaRise),
            suit: medals >= 3,
            trail: self.cups > 0,
            visor: medals >= 8,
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
            // Retain the legacy key in place. Only the second timer setting
            // needs another entry, even on a profile from an earlier release.
            let mut record = format!("{key}/{}", ghost.variant);
            if self
                .ghosts
                .get(&record)
                .is_some_and(|old| old.timer != ghost.timer)
            {
                record.push_str(if ghost.timer { "/timed" } else { "/untimed" });
            }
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
    Unsupported,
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
            // A future release may add more arenas without changing the outer
            // schema. Never replace its progress with an older backup.
            if !(1..=u64::from(schema)).contains(&version)
                || raw["slots"].as_array().is_some_and(|slots| {
                    slots.iter().any(|slot| {
                        slot["defeats"]
                            .as_array()
                            .is_some_and(|a| !known_counts(a.len()))
                    })
                })
            {
                return Read::Unsupported;
            }
            let Ok(mut d) = serde_json::from_value::<Data>(raw) else {
                return Read::Damaged;
            };
            if d.active >= 2 {
                return Read::Damaged;
            }
            if d.schema == 1 && schema == 2 {
                // Missing left-handed controls default to false in Slot.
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
            Read::Valid(data) => {
                store.data = *data;
                // A manual rollback can leave the newer save in the backup.
                // Keep the readable progress and protect both files.
                if matches!(read(&backup, schema), Read::Unsupported) {
                    store.block();
                }
            }
            Read::Unsupported | Read::Unreadable => store.block(),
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

    fn check_counts(slot: &Slot, original: &[u8]) {
        assert_eq!(&slot.defeats[..original.len()], original);
        assert!(slot.defeats[original.len()..].iter().all(|&n| n == 0));
    }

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
    fn eight_arena_profiles_keep_both_slots_and_the_previous_file() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema": schema, "active": 1,
                "slots": [
                    {"level":"rookie", "defeats":[0,1,2,3,4,5,6,255],
                     "best":{"lava_rise/start/normal":2197}, "sound":false,
                     "look":{"color_index":5,"stripe":true}, "last_result":33,
                     "ghosts":{"lava_rise/start/normal/0":{
                         "version":1,"arena":"lava_rise","difficulty":"rookie","seed":42,
                         "variant":0,"assistance":false,"ticks":3,"timer":false,
                         "samples":[[0,0,0],[0,0,-13]]
                     }}},
                    {"level":"pro","defeats":[8,7,6,5,4,3,2,1],
                     "best":{"pentasprint/pro/help":1611},"left":schema == 2,
                     "cups":4,"last_cup":51,"played_tournament":true}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 51)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &[0, 1, 2, 3, 4, 5, 6, 255]);
            check_counts(two, &[8, 7, 6, 5, 4, 3, 2, 1]);
            assert!(!one.sound && one.look.stripe && !one.left);
            assert_eq!(one.look.color_index, 5);
            assert_eq!(two.left, schema == 2);
            assert_eq!(one.ghosts["lava_rise/start/normal/0"].seed, 42);
            assert_eq!(
                one.best_ticks(ArenaId::LavaRise, one.level, false),
                Some(2197)
            );
            assert_eq!(
                two.best_ticks(ArenaId::Pentasprint, two.level, true),
                Some(1611)
            );
            assert_eq!((one.last_result, two.cups, two.last_cup), (33, 4, 51));
            assert!(two.played_tournament);
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    #[test]
    fn ten_arena_upgrade_preserves_records_visor_and_throw_history() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema": schema, "active": 1, "serial": 109,
                "slots": [
                    {"level":"rookie", "defeats":[0,1,2,3,4,5,6,7,8,255],
                     "best":{"star_hunt/start/normal":1834, "ball_toss/start/help":1038}},
                    {"level":"pro", "defeats":[10,9,8,7,6,5,4,3,2,1],
                     "cups":3, "last_result":105, "last_cup":97, "look":{"visor":true},
                     "best":{"lava_rise/pro/normal":1911, "memory_bridge/pro/normal":883,
                             "sweep_final/pro/normal":1800, "stop_go/pro/normal":1582,
                             "rope_run/pro/normal":1662, "chase_maze/pro/normal":2056,
                             "symbol_floor/pro/normal":1733, "pentasprint/pro/normal":1623,
                             "star_hunt/pro/normal":1286, "ball_toss/pro/help":9},
                     "ghosts":{"ball_toss/pro/help/1":{
                         "version":1,"arena":"ball_toss","difficulty":"pro","seed":81,
                         "variant":1,"assistance":true,"ticks":9,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,5,9]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 109)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 255]);
            check_counts(two, &[10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
            assert_eq!((two.cups, two.last_result, two.last_cup), (3, 105, 97));
            assert_eq!(two.medals(), 10);
            assert!(two.look.visor && two.unlocked().visor);
            assert_eq!(
                one.best_ticks(ArenaId::StarHunt, one.level, false),
                Some(1834)
            );
            assert_eq!(two.best_ticks(ArenaId::BallToss, two.level, true), Some(9));
            let ghost = &two.ghosts["ball_toss/pro/help/1"];
            assert_eq!((ghost.hits_at(8), ghost.hits_at(9)), (2, 3));
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for i in 0..2 {
                assert_eq!(saved["slots"][i]["best"], old["slots"][i]["best"]);
                assert_eq!(
                    saved["slots"][i]["defeats"].as_array().unwrap().len(),
                    ARENA_COUNT
                );
            }
            assert_eq!(saved["slots"][1]["ghosts"], old["slots"][1]["ghosts"]);
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    #[test]
    fn twelve_arena_upgrade_preserves_slalom_and_goalkeeper_ghosts() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":241,
                "slots":[
                    {"level":"rookie","defeats":[1,2,3,4,5,6,7,8,9,10,11,255],
                     "best":{"ice_slalom/start/normal":6,"goal_keeper/start/help":1200},
                     "ghosts":{"ice_slalom/start/normal/2":{
                         "version":1,"arena":"ice_slalom","difficulty":"rookie",
                         "seed":27,"variant":2,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,0,0],[8,0,-13],[15,0,-26]]
                     }}},
                    {"level":"pro","defeats":[12,11,10,9,8,7,6,5,4,3,2,1],
                     "last_result":239,"last_cup":182,"cups":5,"left":true,
                     "best":{"ice_slalom/pro/normal":931,"goal_keeper/pro/help":6},
                     "ghosts":{"goal_keeper/pro/help/1":{
                         "version":1,"arena":"goal_keeper","difficulty":"pro",
                         "seed":72,"variant":1,"assistance":true,"ticks":6,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,6]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 241)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 255]);
            check_counts(two, &[12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
            assert_eq!((two.last_result, two.last_cup, two.cups), (239, 182, 5));
            assert!(two.left);
            assert_eq!(
                one.best_ticks(ArenaId::IceSlalom, one.level, false),
                Some(6)
            );
            assert_eq!(
                two.best_ticks(ArenaId::GoalKeeper, two.level, true),
                Some(6)
            );
            let ghost = &two.ghosts["goal_keeper/pro/help/1"];
            assert_eq!((ghost.hits_at(5), ghost.hits_at(6)), (1, 2));
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for i in 0..2 {
                for key in ["best", "ghosts"] {
                    assert_eq!(saved["slots"][i][key], old["slots"][i][key]);
                }
                assert_eq!(
                    saved["slots"][i]["defeats"].as_array().unwrap().len(),
                    ARENA_COUNT
                );
            }
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    #[test]
    fn fourteen_arena_upgrade_keeps_tower_and_balloon_scores_and_both_ghosts() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":342,
                "slots":[
                    {"level":"rookie","defeats":[1,2,3,4,5,6,7,8,9,10,11,12,13,255],
                     "best":{"tower_stack/start/normal":6,"balloon_pop/start/help":1039},
                     "ghosts":{"tower_stack/start/normal/2":{
                         "version":1,"arena":"tower_stack","difficulty":"rookie",
                         "seed":56,"variant":2,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,5]
                     }}},
                    {"level":"pro","defeats":[14,13,12,11,10,9,8,7,6,5,4,3,2,1],
                     "last_result":341,"last_cup":319,"cups":7,"left":true,
                     "look":{"visor":true,"color_index":3},
                     "best":{"lava_rise/pro/normal":1811,"memory_bridge/pro/normal":1231,
                             "star_hunt/pro/normal":1603,"ball_toss/pro/help":908,
                             "ice_slalom/pro/normal":950,"goal_keeper/pro/help":801,
                             "tower_stack/pro/normal":607,"balloon_pop/pro/help":6},
                     "ghosts":{"balloon_pop/pro/help/1":{
                         "version":1,"arena":"balloon_pop","difficulty":"pro",
                         "seed":34,"variant":1,"assistance":true,"ticks":6,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[1,3,6]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 342)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 255]);
            check_counts(two, &[14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
            assert_eq!((two.last_result, two.last_cup, two.cups), (341, 319, 7));
            assert_eq!((two.medals(), two.look.color_index), (8, 3));
            assert!(two.left && two.look.visor && two.unlocked().visor);
            assert_eq!(
                one.best_ticks(ArenaId::TowerStack, one.level, false),
                Some(6)
            );
            assert_eq!(
                two.best_ticks(ArenaId::BalloonPop, two.level, true),
                Some(6)
            );
            assert_eq!(one.ghosts["tower_stack/start/normal/2"].hits_at(4), 1);
            assert_eq!(two.ghosts["balloon_pop/pro/help/1"].hits_at(6), 3);
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for i in 0..2 {
                for key in ["best", "ghosts"] {
                    assert_eq!(saved["slots"][i][key], old["slots"][i][key]);
                }
                assert_eq!(
                    saved["slots"][i]["defeats"].as_array().unwrap().len(),
                    ARENA_COUNT
                );
            }
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    #[test]
    fn sixteen_arena_upgrade_preserves_landing_and_simultaneous_grid_points() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":443,
                "slots":[
                    {"level":"rookie","defeats":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,255],
                     "best":{"moon_landing/start/normal":6,"power_grid/start/help":1270},
                     "ghosts":{"moon_landing/start/normal/0":{
                         "version":1,"arena":"moon_landing","difficulty":"rookie",
                         "seed":84,"variant":0,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,180,0],[5,110,-3],[10,0,-9]]
                     }}},
                    {"level":"pro","defeats":[16,15,14,13,12,11,10,9,8,7,6,5,4,3,2,1],
                     "last_result":442,"last_cup":437,"cups":9,"left":true,
                     "look":{"visor":true,"color_index":6},
                     "best":{"lava_rise/pro/normal":1790,"memory_bridge/pro/normal":1201,
                             "star_hunt/pro/normal":1503,"ball_toss/pro/help":900,
                             "tower_stack/pro/normal":844,"balloon_pop/pro/help":681,
                             "moon_landing/pro/normal":728,"power_grid/pro/help":6},
                     "ghosts":{"power_grid/pro/help/1":{
                         "version":1,"arena":"power_grid","difficulty":"pro",
                         "seed":28,"variant":1,"assistance":true,"ticks":6,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,2,6]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 443)
            );
            let [one, two] = &store.data.slots;
            check_counts(
                one,
                &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 255],
            );
            check_counts(
                two,
                &[16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1],
            );
            assert_eq!((two.last_result, two.last_cup, two.cups), (442, 437, 9));
            assert_eq!((two.medals(), two.look.color_index), (8, 6));
            assert!(two.left && two.look.visor && two.unlocked().visor);
            assert_eq!(
                one.best_ticks(ArenaId::MoonLanding, one.level, false),
                Some(6)
            );
            assert_eq!(two.best_ticks(ArenaId::PowerGrid, two.level, true), Some(6));
            let grid = &two.ghosts["power_grid/pro/help/1"];
            assert_eq!(
                (grid.hits_at(1), grid.hits_at(2), grid.hits_at(6)),
                (0, 2, 3)
            );
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for i in 0..2 {
                for key in ["best", "ghosts"] {
                    assert_eq!(saved["slots"][i][key], old["slots"][i][key]);
                }
                assert_eq!(
                    saved["slots"][i]["defeats"].as_array().unwrap().len(),
                    ARENA_COUNT
                );
            }
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    #[test]
    fn eighteen_arena_upgrade_keeps_treasure_and_pairs_ghosts_in_both_schemas() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":501,
                "slots":[
                    {"level":"rookie","defeats":[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,255],
                     "best":{"sea_treasure/start/normal":6,"find_pairs/start/help":860},
                     "ghosts":{"sea_treasure/start/normal/2":{
                         "version":1,"arena":"sea_treasure","difficulty":"rookie",
                         "seed":26,"variant":2,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,0,0],[4,1,18],[9,0,32]],"hit_ticks":[3,6]
                     }}},
                    {"level":"pro","defeats":[18,17,16,15,14,13,12,11,10,9,8,7,6,5,4,3,2,1],
                     "last_result":500,"last_cup":471,"cups":12,"left":true,
                     "look":{"visor":true,"color_index":3},
                     "best":{"lava_rise/pro/normal":1751,"memory_bridge/pro/normal":1234,
                             "tower_stack/pro/normal":692,"balloon_pop/pro/help":677,
                             "moon_landing/pro/normal":711,"power_grid/pro/help":825,
                             "sea_treasure/pro/normal":874,"find_pairs/pro/help":9},
                     "ghosts":{"find_pairs/pro/help/1":{
                         "version":1,"arena":"find_pairs","difficulty":"pro",
                         "seed":51,"variant":1,"assistance":true,"ticks":9,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,5,9]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 501)
            );
            let [one, two] = &store.data.slots;
            check_counts(
                one,
                &[
                    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 255,
                ],
            );
            check_counts(
                two,
                &[
                    18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1,
                ],
            );
            assert_eq!((two.last_result, two.last_cup, two.cups), (500, 471, 12));
            assert_eq!((two.medals(), two.look.color_index), (8, 3));
            assert!(two.left && two.look.visor && two.unlocked().visor);
            assert_eq!(
                one.best_ticks(ArenaId::SeaTreasure, one.level, false),
                Some(6)
            );
            assert_eq!(two.best_ticks(ArenaId::FindPairs, two.level, true), Some(9));
            assert_eq!(one.ghosts["sea_treasure/start/normal/2"].hits_at(4), 1);
            assert_eq!(two.ghosts["find_pairs/pro/help/1"].hits_at(9), 3);
            for arena in [ArenaId::FireCrew, ArenaId::IcePenguin] {
                assert!(!one.won(arena) && !two.won(arena));
            }
            assert!(store.save());
            assert_eq!(fs::read(dir.path().join("profiles.bak")).unwrap(), bytes);
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for i in 0..2 {
                for key in ["best", "ghosts"] {
                    assert_eq!(saved["slots"][i][key], old["slots"][i][key]);
                }
                assert_eq!(
                    saved["slots"][i]["defeats"].as_array().unwrap().len(),
                    ARENA_COUNT
                );
            }
            assert_eq!(Store::load(dir.path().to_owned(), 2).data, store.data);
        }
    }
    fn check_replays_and_backup(store: &mut Store, old: &serde_json::Value, bytes: &[u8]) {
        let path = store.folder.join("profiles.json");
        let backup = store.folder.join("profiles.bak");
        for slot in &store.data.slots {
            for ghost in slot.ghosts.values() {
                // A profile may switch levels without losing previous replays.
                let mut game =
                    Session::training(ghost.arena, ghost.difficulty, ghost.seed, ghost.variant);
                game.set_timer(ghost.timer);
                game.set_assistance(ghost.assistance);
                assert!(ghost.compatible(&game));
            }
        }
        assert!(store.save());
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for i in 0..2 {
            for key in ["best", "ghosts"] {
                assert_eq!(saved["slots"][i][key], old["slots"][i][key]);
            }
            assert_eq!(
                saved["slots"][i]["defeats"].as_array().unwrap().len(),
                ARENA_COUNT
            );
        }
        assert_eq!(Store::load(store.folder.clone(), 2).data, store.data);
        // The first backup after upgrading still has the old counter length.
        fs::write(&path, b"{").unwrap();
        let mut recovered = Store::load(store.folder.clone(), 2);
        assert_eq!(recovered.data, store.data);
        assert!(recovered.save());
        assert_eq!(fs::read(&backup).unwrap(), bytes);
        assert_eq!(Store::load(store.folder.clone(), 2).data, store.data);
    }

    #[test]
    fn twenty_arena_upgrade_keeps_playable_ghosts_and_appends_empty_counters() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let first = (1..=20_u8).collect::<Vec<_>>();
            let second = (1..=20_u8).rev().collect::<Vec<_>>();
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":700,
                "slots":[
                    {"level":"rookie","defeats":first,"sound":false,
                     "best":{"fire_crew/start/normal":6,"ice_penguin/start/help":981},
                     "ghosts":{"fire_crew/start/normal/2":{
                         "version":1,"arena":"fire_crew","difficulty":"rookie",
                         "seed":27,"variant":2,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[2,4,6]
                     }}},
                    {"level":"pro","defeats":second,"last_result":702,"last_cup":681,
                     "cups":5,"look":{"visor":true,"color_index":6},
                     "best":{"lava_rise/pro/normal":1789,"memory_bridge/pro/help":1223,
                             "tower_stack/pro/normal":700,"moon_landing/pro/help":811,
                             "sea_treasure/pro/normal":878,"find_pairs/pro/help":931,
                             "fire_crew/pro/normal":1102,"ice_penguin/pro/help":9},
                     "ghosts":{"ice_penguin/pro/help/1":{
                         "version":1,"arena":"ice_penguin","difficulty":"pro",
                         "seed":44,"variant":1,"assistance":true,"ticks":9,"timer":true,
                         "samples":[[0,0,0],[0,0,5],[0,0,10],[0,0,15]],"hit_ticks":[2,5,7,8]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.active, store.data.serial),
                (2, 1, 702)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &first);
            check_counts(two, &second);
            assert!(!one.sound);
            assert_eq!((two.cups, two.medals(), two.look.color_index), (5, 8, 6));
            assert!(two.look.visor && two.unlocked().visor && two.unlocked().trail);
            for slot in &store.data.slots {
                for arena in [ArenaId::RescueBoat, ArenaId::IceCream] {
                    assert!(!slot.won(arena));
                }
            }
            assert_eq!(one.ghosts["fire_crew/start/normal/2"].hits_at(4), 2);
            assert_eq!(two.ghosts["ice_penguin/pro/help/1"].hits_at(9), 4);
            check_replays_and_backup(&mut store, &old, &bytes);
        }
    }
    #[test]
    fn twenty_two_arena_profiles_and_their_backup_retain_both_replays() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("profiles.json");
            let first = (1..=22_u8).collect::<Vec<_>>();
            let second = (1..=22_u8).rev().collect::<Vec<_>>();
            let old = serde_json::json!({
                "schema":schema,"active":1,"serial":808,
                "slots":[
                    {"level":"rookie","defeats":first,"sound":false,"eco":true,
                     "best":{"rescue_boat/start/normal":6,"ice_cream/start/help":713},
                     "ghosts":{"rescue_boat/start/normal/2":{
                         "version":1,"arena":"rescue_boat","difficulty":"rookie",
                         "seed":35,"variant":2,"assistance":false,"ticks":6,"timer":false,
                         "samples":[[0,0,0],[4,0,0],[12,0,0]],"hit_ticks":[3,6]
                     }}},
                    {"level":"pro","defeats":second,"last_result":807,"last_cup":791,
                     "cups":4,"look":{"visor":true,"color_index":5},"left":true,
                     "best":{"lava_rise/pro/normal":1592,"memory_bridge/pro/help":998,
                             "sea_treasure/pro/normal":819,"find_pairs/pro/help":973,
                             "fire_crew/pro/normal":1067,"ice_penguin/pro/help":693,
                             "rescue_boat/pro/normal":941,"ice_cream/pro/help":9},
                     "ghosts":{"ice_cream/pro/help/1":{
                         "version":1,"arena":"ice_cream","difficulty":"pro",
                         "seed":51,"variant":1,"assistance":true,"ticks":9,"timer":true,
                         "samples":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"hit_ticks":[1,3,6,9]
                     }}}
                ]
            });
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(&path, &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.serial, store.data.active),
                (2, 808, 1)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &first);
            check_counts(two, &second);
            assert!(!one.sound && one.eco && two.left && two.look.visor);
            assert_eq!(
                (one.medals(), two.medals(), two.cups, two.look.color_index),
                (2, 8, 4, 5)
            );
            let rewards = two.unlocked();
            assert!(rewards.stripe && rewards.suit && rewards.visor && rewards.trail);
            for slot in &store.data.slots {
                assert!(!slot.won(ArenaId::MiniGolf) && !slot.won(ArenaId::TrafficJam));
            }
            assert_eq!(one.ghosts["rescue_boat/start/normal/2"].hits_at(5), 1);
            assert_eq!(two.ghosts["ice_cream/pro/help/1"].hits_at(9), 4);
            check_replays_and_backup(&mut store, &old, &bytes);
        }
    }
    #[test]
    fn twenty_four_arena_upgrade_keeps_both_difficulties_and_profiles() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let first = (1..=24_u8).collect::<Vec<_>>();
            let second = (1..=24_u8).rev().collect::<Vec<_>>();
            let mut old = serde_json::json!({
                "schema":schema,"active":1,"serial":1008,
                "slots":[
                    {"level":"rookie","defeats":first,"sound":false,"eco":true,
                     "look":{"visor":true,"color_index":6},"best":{},
                     "ghosts":{"mini_golf/pro/help/2":{
                         "version":1,"arena":"mini_golf","difficulty":"pro",
                         "seed":53,"variant":2,"assistance":true,"ticks":6,"timer":true,
                         "samples":[[0,0,0],[4,0,0],[12,0,0]],"hit_ticks":[2,4,6]
                     }}},
                    {"level":"pro","defeats":second,"last_result":1007,"last_cup":984,
                     "cups":7,"look":{"visor":true,"color_index":3},"left":true,"best":{},
                     "ghosts":{"traffic_jam/start/normal/1":{
                         "version":1,"arena":"traffic_jam","difficulty":"rookie",
                         "seed":68,"variant":1,"assistance":false,"ticks":9,"timer":false,
                         "samples":[[0,0,0],[0,0,3],[0,0,6],[0,0,9]],"hit_ticks":[3,6,9]
                     }}}
                ]
            });
            for i in 0..2 {
                let best = &mut old["slots"][i]["best"];
                for arena in &ArenaId::ALL[..24] {
                    for (category, filter) in
                        ["start/normal", "start/help", "pro/normal", "pro/help"]
                            .into_iter()
                            .enumerate()
                    {
                        let ticks = 600 + 200 * i + 4 * (*arena as usize) + category;
                        best[format!("{}/{filter}", arena.id())] = ticks.into();
                    }
                }
            }
            old["slots"][0]["best"]["mini_golf/pro/help"] = 6.into();
            old["slots"][1]["best"]["traffic_jam/start/normal"] = 9.into();
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(dir.path().join("profiles.json"), &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(
                (store.data.schema, store.data.serial, store.data.active),
                (2, 1008, 1)
            );
            let [one, two] = &store.data.slots;
            check_counts(one, &first);
            check_counts(two, &second);
            assert_eq!(
                (one.level, two.level),
                (Difficulty::Rookie, Difficulty::Pro)
            );
            assert!(!one.sound && one.eco && two.left);
            assert_eq!((one.look.color_index, two.look.color_index), (6, 3));
            assert_eq!((two.cups, two.last_cup, two.last_result), (7, 984, 1007));
            for slot in &store.data.slots {
                assert_eq!((slot.medals(), slot.best.len()), (24, 96));
                assert!(!slot.won(ArenaId::FlowerTrail) && !slot.won(ArenaId::FruitRush));
                let rewards = slot.unlocked();
                assert!(rewards.stripe && rewards.suit && rewards.visor && slot.look.visor);
                assert_eq!(rewards.trail, slot.cups > 0);
            }
            assert_eq!(
                one.best_ticks(ArenaId::MiniGolf, Difficulty::Pro, true),
                Some(6)
            );
            assert_eq!(
                two.best_ticks(ArenaId::TrafficJam, Difficulty::Rookie, false),
                Some(9)
            );
            assert_eq!(one.ghosts["mini_golf/pro/help/2"].hits_at(5), 2);
            assert_eq!(two.ghosts["traffic_jam/start/normal/1"].hits_at(9), 3);
            check_replays_and_backup(&mut store, &old, &bytes);
        }
    }
    #[test]
    fn twenty_six_arena_upgrade_keeps_each_profile_and_both_timers() {
        for schema in [1, 2] {
            let dir = tempfile::tempdir().unwrap();
            let mut old = serde_json::to_value(Data::default()).unwrap();
            old["schema"] = schema.into();
            old["active"] = 1.into();
            old["serial"] = 125.into();
            for i in 0..2 {
                let slot = &mut old["slots"][i];
                slot["defeats"] = serde_json::json!(vec![i + 1; 26]);
                slot["look"]["color_index"] = (i + 2).into();
                slot["cups"] = (i + 3).into();
                for arena in &ArenaId::ALL[..26] {
                    slot["best"][format!("{}/start/normal", arena.id())] = (930 + i).into();
                }
                for (suffix, timer) in [("", true), ("/untimed", false)] {
                    slot["ghosts"][format!("fruit_rush/start/normal/1{suffix}")] = serde_json::json!({
                        "version":1,"arena":"fruit_rush","difficulty":"rookie","seed":34+i,
                        "variant":1,"assistance":false,"ticks":9,"timer":timer,
                        "samples":[[0,0,0],[0,0,3],[0,0,6],[0,0,9]],"hit_ticks":[3,6,9]
                    });
                }
            }
            let bytes = serde_json::to_vec(&old).unwrap();
            fs::write(dir.path().join("profiles.json"), &bytes).unwrap();
            let mut store = Store::load(dir.path().to_owned(), 2);
            assert!(store.warning.is_none());
            assert_eq!(store.data.active, 1);
            for (i, slot) in store.data.slots.iter().enumerate() {
                check_counts(slot, &[i as u8 + 1; 26]);
                assert_eq!(slot.medals(), 26);
                assert_eq!(slot.look.color_index as usize, i + 2);
                assert_eq!(slot.cups as usize, i + 3);
                assert!(!slot.won(ArenaId::LightBeam) && !slot.won(ArenaId::CrystalBounce));
                assert_eq!(slot.ghosts.len(), 2);
            }
            check_replays_and_backup(&mut store, &old, &bytes);
        }
    }
    #[test]
    fn new_arenas_extend_the_saved_order_and_keep_the_visor() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::load(dir.path().to_owned(), 2);
        let slot = store.edit();
        let ids = [
            "lava_rise",
            "memory_bridge",
            "sweep_final",
            "stop_go",
            "rope_run",
            "chase_maze",
            "symbol_floor",
            "pentasprint",
            "star_hunt",
            "ball_toss",
            "ice_slalom",
            "goal_keeper",
            "tower_stack",
            "balloon_pop",
            "moon_landing",
            "power_grid",
            "sea_treasure",
            "find_pairs",
            "fire_crew",
            "ice_penguin",
            "rescue_boat",
            "ice_cream",
            "mini_golf",
            "traffic_jam",
            "flower_trail",
            "fruit_rush",
            "light_beam",
            "crystal_bounce",
        ];
        assert_eq!(ARENA_COUNT, ids.len());
        for (i, arena) in ArenaId::ALL.into_iter().enumerate() {
            assert_eq!((arena as usize, arena.id()), (i, ids[i]));
            if i < 8 {
                slot.best.insert(format!("{}/start/normal", ids[i]), 999);
                assert_eq!(slot.unlocked().visor, i == 7);
            }
        }
        slot.look.visor = true;
        for (i, arena) in ArenaId::ALL.into_iter().skip(8).enumerate() {
            let mut round = Session::training(arena, slot.level, 42, 0);
            round.outcome = RoundOutcome::Lost(rules::LossReason::Timeout);
            let id = 1 + i as u64 * 2;
            slot.record(&round, id, 0, true);
            assert_eq!(slot.defeats[arena as usize], 1);
            assert_eq!(slot.defeats.iter().sum::<u8>(), 1);
            round.tick = 600 + i as u32;
            round.outcome = RoundOutcome::Completed;
            slot.record(&round, id + 1, 0, true);
            assert_eq!(slot.defeats[arena as usize], 0);
            assert_eq!(slot.best_ticks(arena, slot.level, false), Some(round.tick));
            let key = format!("{}/start/normal/0", arena.id());
            assert_eq!(slot.ghosts[&key].arena, arena);
            assert_eq!(slot.medals(), 9 + i);
            assert!(slot.unlocked().visor && slot.look.visor);
        }
        for (i, arena) in ArenaId::ALL.into_iter().skip(8).enumerate() {
            slot.defeats[arena as usize] = (i + 1) as u8;
        }
        store.data.serial = slot.last_result;
        assert!(store.save());
        let loaded = Store::load(dir.path().to_owned(), 2);
        assert_eq!(loaded.data, store.data);
        assert!(loaded.slot().unlocked().visor);
        assert_eq!(loaded.data.slots[1], Data::default().slots[1]);
    }
    #[test]
    fn unsupported_counts_cannot_be_overwritten_even_with_a_valid_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profiles.json");
        let mut store = Store::load(dir.path().to_owned(), 2);
        assert!(store.save());
        for len in [9, 11, 13, 15, 17, 19, 21, 23, 25, 27, ARENA_COUNT + 1] {
            let mut file = serde_json::to_value(&store.data).unwrap();
            file["slots"][1]["defeats"] = serde_json::json!(vec![1; len]);
            let bytes = serde_json::to_vec(&file).unwrap();
            fs::write(&path, &bytes).unwrap();
            assert!(!Store::load(dir.path().to_owned(), 2).save());
            assert!(!store.save());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }
    #[test]
    fn unsupported_backup_survives_loading_an_older_primary_file() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("profiles.json");
        let backup = dir.path().join("profiles.bak");
        let mut store = Store::load(dir.path().to_owned(), 2);
        store.edit().cups = 7;
        assert!(store.save());
        let original = fs::read(&main).unwrap();
        for future in [
            serde_json::json!({"schema":99}),
            serde_json::json!({"schema":2,"slots":[{},{"defeats":vec![1;ARENA_COUNT + 1]}]}),
        ] {
            let bytes = serde_json::to_vec(&future).unwrap();
            fs::write(&backup, &bytes).unwrap();
            let mut loaded = Store::load(dir.path().to_owned(), 2);
            assert_eq!(loaded.slot().cups, 7);
            assert!(!loaded.save());
            assert_eq!(fs::read(&backup).unwrap(), bytes);
            assert_eq!(fs::read(&main).unwrap(), original);
        }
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
