use crate::core::storage::data::DATA;
use crate::core::utils::fs;
use chrono::{Datelike, Local, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs as std_fs,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use tauri::Emitter;

const VALID_ACHIEVEMENTS: &[&str] = &[
    "FIRST_GAME",
    "PLAYED_1Hour",
    "PLAYED_10Hours",
    "SECRET_FINDER",
    "FREQUENT_FLYER",
    "BETA_TESTER",
    "COLLECTOR",
    "NIGHT_OWL",
    "EARLY_BIRD",
    "WEEKEND_WARRIOR",
    "CHAT_FIRST_MESSAGE",
    "THEME_CHANGER",
    "NIGHT_SESSION",
    "SPEED_RUNNER",
    "LOYAL_USER",
    "MULTI_CLIENT",
];

#[derive(Clone, Copy, Debug)]
pub enum AchievementEvent {
    FirstGame,
    PlayedOneHour,
    PlayedTenHours,
    SecretFinder,
    FrequentFlyer,
    BetaTester,
    Collector,
    NightOwl,
    EarlyBird,
    WeekendWarrior,
    ChatFirstMessage,
    ThemeChanger,
    NightSession,
    SpeedRunner,
    LoyalUser,
    MultiClient,
}

impl AchievementEvent {
    fn key(self) -> &'static str {
        match self {
            Self::FirstGame => "FIRST_GAME",
            Self::PlayedOneHour => "PLAYED_1Hour",
            Self::PlayedTenHours => "PLAYED_10Hours",
            Self::SecretFinder => "SECRET_FINDER",
            Self::FrequentFlyer => "FREQUENT_FLYER",
            Self::BetaTester => "BETA_TESTER",
            Self::Collector => "COLLECTOR",
            Self::NightOwl => "NIGHT_OWL",
            Self::EarlyBird => "EARLY_BIRD",
            Self::WeekendWarrior => "WEEKEND_WARRIOR",
            Self::ChatFirstMessage => "CHAT_FIRST_MESSAGE",
            Self::ThemeChanger => "THEME_CHANGER",
            Self::NightSession => "NIGHT_SESSION",
            Self::SpeedRunner => "SPEED_RUNNER",
            Self::LoyalUser => "LOYAL_USER",
            Self::MultiClient => "MULTI_CLIENT",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockedAchievement {
    pub key: String,
    pub unlocked_at: String,
}

#[derive(Default, Deserialize, Serialize)]
struct AchievementStore {
    unlocked: HashMap<String, String>,
    #[serde(default)]
    total_launches: u32,
    #[serde(default)]
    total_playtime_seconds: u64,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    session_clients: HashSet<String>,
}

impl AchievementStore {
    fn load(path: PathBuf) -> Self {
        let mut store = match std_fs::read(&path) {
            Ok(contents) => match serde_json::from_slice(&contents) {
                Ok(store) => store,
                Err(error) => {
                    crate::log_warn!("Failed to parse achievement store: {}", error);
                    let backup_path = path.with_extension("bak");
                    let _ = std_fs::copy(&path, backup_path);
                    Self::load_legacy_store()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::load_legacy_store(),
            Err(error) => {
                crate::log_error!("Failed to read achievements: {}", error);
                Self::default()
            }
        };
        store.path = path;
        store
            .unlocked
            .retain(|key, value| VALID_ACHIEVEMENTS.contains(&key.as_str()) && !value.is_empty());
        store
    }

    fn load_legacy_store() -> Self {
        let legacy_path = DATA.get_local("aci.json");
        let Ok(contents) = std_fs::read(legacy_path) else {
            return Self::default();
        };
        let Ok(root) = serde_json::from_slice::<serde_json::Value>(&contents) else {
            return Self::default();
        };
        let Some(legacy) = root.get("local_achievements").and_then(|v| v.as_object()) else {
            return Self::default();
        };

        let unlocked = legacy
            .iter()
            .filter_map(|(key, value)| {
                let timestamp = value.as_str()?;
                VALID_ACHIEVEMENTS
                    .contains(&key.as_str())
                    .then(|| (key.clone(), timestamp.to_string()))
            })
            .collect();

        Self {
            unlocked,
            total_launches: 0,
            total_playtime_seconds: 0,
            path: PathBuf::new(),
            session_clients: HashSet::new(),
        }
    }

    fn record_events(&mut self, events: &[AchievementEvent]) -> Result<Vec<String>, String> {
        let timestamp = Utc::now().to_rfc3339();
        let mut newly_unlocked = Vec::new();
        for event in events {
            if !self.unlocked.contains_key(event.key()) {
                self.unlocked
                    .insert(event.key().to_string(), timestamp.clone());
                newly_unlocked.push(event.key().to_string());
            }
        }
        self.save()?;
        for key in &newly_unlocked {
            notify_unlocked(key);
        }
        Ok(newly_unlocked)
    }

    fn save(&self) -> Result<(), String> {
        let contents = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("Failed to serialize achievements: {error}"))?;
        fs::atomic_write(&self.path, &contents)
            .map_err(|error| format!("Failed to save achievements: {error}"))
    }

    fn unlocked(&self) -> Vec<UnlockedAchievement> {
        self.unlocked
            .iter()
            .map(|(key, unlocked_at)| UnlockedAchievement {
                key: key.clone(),
                unlocked_at: unlocked_at.clone(),
            })
            .collect()
    }
}

pub fn record_event(event: AchievementEvent) -> Result<bool, String> {
    let mut store = ACHIEVEMENTS
        .lock()
        .map_err(|_| "Achievement storage is unavailable".to_string())?;
    if store.unlocked.contains_key(event.key()) {
        return Ok(false);
    }
    Ok(!store.record_events(&[event])?.is_empty())
}

pub fn record_client_launch(client_name: &str) -> Result<(), String> {
    let mut store = ACHIEVEMENTS
        .lock()
        .map_err(|_| "Achievement storage is unavailable".to_string())?;
    store.total_launches = store.total_launches.saturating_add(1);

    let mut events = Vec::new();
    if store.total_launches >= 1 {
        events.push(AchievementEvent::FirstGame);
        if crate::core::utils::helpers::is_development_enabled()
            || env!("GIT_BRANCH").eq_ignore_ascii_case("dev")
        {
            events.push(AchievementEvent::BetaTester);
        }
    }
    if store.total_launches >= 50 {
        events.push(AchievementEvent::FrequentFlyer);
    }
    if store.total_launches >= 100 {
        events.push(AchievementEvent::LoyalUser);
    }

    let now = Local::now();
    let hour = now.hour();
    if (2..5).contains(&hour) {
        events.push(AchievementEvent::NightOwl);
    }
    if (5..8).contains(&hour) {
        events.push(AchievementEvent::EarlyBird);
    }
    if matches!(now.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
        events.push(AchievementEvent::WeekendWarrior);
    }
    if hour < 4 {
        events.push(AchievementEvent::NightSession);
    }
    if Instant::now().duration_since(*APP_STARTED_AT) <= Duration::from_secs(10) {
        events.push(AchievementEvent::SpeedRunner);
    }

    store.session_clients.insert(client_name.to_string());
    if store.session_clients.len() >= 3 {
        events.push(AchievementEvent::MultiClient);
    }

    store.record_events(&events).map(|_| ())
}

pub fn record_client_playtime(duration: Duration) -> Result<(), String> {
    let mut store = ACHIEVEMENTS
        .lock()
        .map_err(|_| "Achievement storage is unavailable".to_string())?;
    store.total_playtime_seconds = store
        .total_playtime_seconds
        .saturating_add(duration.as_secs());

    let mut events = Vec::new();
    if store.total_playtime_seconds >= 60 * 60 {
        events.push(AchievementEvent::PlayedOneHour);
    }
    if store.total_playtime_seconds >= 10 * 60 * 60 {
        events.push(AchievementEvent::PlayedTenHours);
    }
    store.record_events(&events).map(|_| ())
}

pub fn get_unlocked() -> Result<Vec<UnlockedAchievement>, String> {
    Ok(ACHIEVEMENTS
        .lock()
        .map_err(|_| "Achievement storage is unavailable".to_string())?
        .unlocked())
}

static ACHIEVEMENTS: LazyLock<Mutex<AchievementStore>> =
    LazyLock::new(|| Mutex::new(AchievementStore::load(DATA.get_local("achievements.json"))));
static APP_STARTED_AT: LazyLock<Instant> = LazyLock::new(Instant::now);

pub fn initialize_runtime() {
    LazyLock::force(&APP_STARTED_AT);
}

fn notify_unlocked(key: &str) {
    let app_handle = crate::core::storage::data::APP_HANDLE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    if let Some(app_handle) = app_handle {
        if let Err(error) =
            app_handle.emit("achievement-unlocked", serde_json::json!({ "key": key }))
        {
            crate::log_warn!("Failed to notify achievement unlock: {}", error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achievement_events_map_to_fixed_keys() {
        assert_eq!(AchievementEvent::FirstGame.key(), "FIRST_GAME");
        assert_eq!(AchievementEvent::ThemeChanger.key(), "THEME_CHANGER");
    }

    #[test]
    fn legacy_store_ignores_unknown_keys() {
        let legacy = serde_json::json!({
            "FIRST_GAME": "2026-01-01T00:00:00Z",
            "NOT_AN_ACHIEVEMENT": "2026-01-01T00:00:00Z"
        });
        let unlocked = legacy
            .as_object()
            .unwrap()
            .iter()
            .filter_map(|(key, value)| {
                let timestamp = value.as_str()?;
                VALID_ACHIEVEMENTS
                    .contains(&key.as_str())
                    .then(|| (key.clone(), timestamp.to_string()))
            })
            .collect::<HashMap<_, _>>();

        assert_eq!(unlocked.len(), 1);
        assert!(unlocked.contains_key("FIRST_GAME"));
    }

    #[test]
    fn event_store_persists_only_once() {
        let path = std::env::temp_dir().join(format!(
            "collapseloader-achievements-{}.json",
            uuid::Uuid::new_v4()
        ));
        let mut store = AchievementStore {
            path: path.clone(),
            ..Default::default()
        };

        assert_eq!(
            store.record_events(&[AchievementEvent::FirstGame]).unwrap(),
            vec!["FIRST_GAME".to_string()]
        );
        assert!(store
            .record_events(&[AchievementEvent::FirstGame])
            .unwrap()
            .is_empty());

        let persisted = std_fs::read(&path).unwrap();
        let loaded: AchievementStore = serde_json::from_slice(&persisted).unwrap();
        assert!(loaded.unlocked.contains_key("FIRST_GAME"));
        let _ = std_fs::remove_file(path);
    }
}
