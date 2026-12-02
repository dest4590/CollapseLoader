use crate::core::storage::achievements::{self, UnlockedAchievement};

#[tauri::command]
pub fn get_local_achievements() -> Result<Vec<UnlockedAchievement>, String> {
    achievements::get_unlocked()
}
