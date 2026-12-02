pub mod data_folder;
pub mod tray;

pub use data_folder::*;
pub use tray::*;

use base64::{engine::general_purpose, Engine};

use crate::core::storage::launch_history::LaunchEntry;
use crate::core::utils::discord_rpc;
use crate::core::utils::fs as fs_utils;
use crate::core::utils::globals::{API_SERVERS, CDN_SERVERS, CODENAME};
use crate::core::utils::helpers::is_development_enabled;
use crate::core::{network::servers::SERVERS, storage::data::DATA};
use crate::AppState;
use crate::{log_debug, log_error, log_info, log_warn};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{State, Theme, Window};

#[tauri::command]
pub fn cancel_download(name: String) -> Result<bool, String> {
    Ok(crate::core::network::downloader::cancel_download(&name))
}

#[tauri::command]
pub fn pause_download(name: String) -> Result<bool, String> {
    Ok(crate::core::network::downloader::pause_download(&name))
}

#[tauri::command]
pub fn resume_download(name: String) -> Result<bool, String> {
    Ok(crate::core::network::downloader::resume_download(&name))
}

#[tauri::command]
pub fn get_download_states(
) -> Result<Vec<crate::core::network::downloader::DownloadSnapshot>, String> {
    Ok(crate::core::network::downloader::active_download_states())
}

#[tauri::command]
pub fn get_version() -> Result<serde_json::Value, String> {
    let result = serde_json::json!({
      "version":  env!("CARGO_PKG_VERSION").to_string(),
      "codename": CODENAME,
      "commitHash": env!("GIT_HASH").to_string(),
      "commitMessage": env!("GIT_COMMIT_BODY").to_string(),
      "branch": env!("GIT_BRANCH").to_string(),
      "development": env!("DEVELOPMENT").to_lowercase(),
    });

    Ok(result)
}

#[tauri::command]
pub fn is_development() -> Result<bool, String> {
    Ok(is_development_enabled())
}

#[tauri::command]
pub fn open_data_folder() -> Result<String, String> {
    let path = DATA.root_dir.lock().unwrap().to_string_lossy().to_string();
    log_info!("Opening data folder at: {}", path);

    if let Err(e) = open::that(&path) {
        log_error!("Failed to open data folder at {}: {}", path, e);
        return Err(format!("Failed to open data folder: {e}"));
    }

    Ok(path)
}

#[tauri::command]
pub async fn reset_requirements() -> Result<(), String> {
    if let Err(e) = DATA.reset_requirements().await {
        log_error!("Failed to reset requirements: {}", e);
        return Err(format!("Failed to reset requirements: {e}"));
    }
    log_info!("Client requirements reset successfully");
    Ok(())
}

#[tauri::command]
pub fn get_data_folder() -> Result<String, String> {
    let path = DATA.root_dir.lock().unwrap().to_string_lossy().to_string();
    // log_debug!("Getting data folder path: {}", path);
    Ok(path)
}

#[tauri::command]
pub async fn get_api_url() -> Result<String, String> {
    SERVERS.wait_for_initial_check().await;
    SERVERS.get_api_server_url().map_or_else(
        || {
            Ok(API_SERVERS
                .first()
                .map(|s| s.url.clone())
                .unwrap_or_default())
        },
        Ok,
    )
}

#[tauri::command]
pub async fn get_cdn_url() -> Result<String, String> {
    SERVERS.wait_for_initial_check().await;
    SERVERS.get_cdn_server_url().map_or_else(
        || {
            Ok(CDN_SERVERS
                .first()
                .map(|s| s.url.clone())
                .unwrap_or_default())
        },
        Ok,
    )
}

// #[tauri::command]
// pub fn get_api_version() -> Result<String, String> {
//     Ok(API_VERSION.to_string())
// }

#[tauri::command]
pub async fn encode_base64(input: String) -> Result<String, String> {
    let encoded = general_purpose::STANDARD.encode(input);
    Ok(encoded)
}

#[tauri::command]
pub async fn decode_base64(input: String) -> Result<String, String> {
    general_purpose::STANDARD.decode(&input).ok().map_or_else(
        || {
            log_warn!("Failed to decode Base64 string");
            Err("Failed to decode base64".to_string())
        },
        |decoded| {
            String::from_utf8(decoded).map_err(|e| {
                log_warn!("Failed to convert decoded bytes to UTF-8 string: {}", e);
                "Failed to decode base64 to UTF-8 string".to_string()
            })
        },
    )
}

#[tauri::command]
pub fn update_presence(details: String, state: String) -> Result<(), String> {
    log_debug!(
        "Updating Discord presence: details='{}', state='{}'",
        details,
        state
    );
    discord_rpc::update_activity_async(details, state);
    Ok(())
}

#[tauri::command]
pub fn is_macos() -> bool {
    cfg!(target_os = "macos")
}

#[tauri::command]
pub fn set_window_theme(window: Window, theme: String) {
    std::thread::spawn(move || {
        let target_theme = match theme.as_str() {
            "dark" => Some(Theme::Dark),
            "light" => Some(Theme::Light),
            _ => None,
        };

        if let Some(t) = target_theme {
            let _ = window.set_theme(Some(t));
        }
    });
}

#[derive(serde::Serialize, Clone)]
pub struct StorageUsage {
    pub clients: u64,
    pub libraries: u64,
    pub natives: u64,
    pub assets: u64,
    pub java: u64,
    pub other: u64,
    pub total: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StorageCategory {
    Libraries,
    Natives,
    Assets,
    Clients,
    Java,
    Other,
}

#[derive(Default)]
struct StorageBreakdown {
    clients: u64,
    libraries: u64,
    natives: u64,
    assets: u64,
    java: u64,
    total: u64,
}

fn classify_storage_entry(name: &str) -> StorageCategory {
    match name {
        "libraries" | "libraries-fabric" | "libraries-legacy" => StorageCategory::Libraries,
        "natives"
        | "natives-macos-x64"
        | "natives-macos-arm64"
        | "natives-linux"
        | "natives-legacy"
        | "natives-legacy-linux"
        | "natives-fabric" => StorageCategory::Natives,
        "assets" | "assets-fabric" => StorageCategory::Assets,
        "minecraft-versions" | "custom_clients" => StorageCategory::Clients,
        _ if name.starts_with("jdk") => StorageCategory::Java,
        _ if fs_utils::SYSTEM_DIRS.contains(&name) => StorageCategory::Other,
        _ => StorageCategory::Clients,
    }
}

fn add_storage_size(breakdown: &mut StorageBreakdown, category: StorageCategory, size: u64) {
    breakdown.total += size;
    match category {
        StorageCategory::Libraries => breakdown.libraries += size,
        StorageCategory::Natives => breakdown.natives += size,
        StorageCategory::Assets => breakdown.assets += size,
        StorageCategory::Clients => breakdown.clients += size,
        StorageCategory::Java => breakdown.java += size,
        StorageCategory::Other => {}
    }
}

fn walk_storage_dir(path: &Path, category: StorageCategory, breakdown: &mut StorageBreakdown) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };

    for entry in entries.flatten() {
        let entry_path = entry.path();
        if entry_path.is_dir() {
            walk_storage_dir(&entry_path, category, breakdown);
        } else if let Ok(meta) = fs::metadata(&entry_path) {
            add_storage_size(breakdown, category, meta.len());
        }
    }
}

pub(crate) fn compute_storage_usage(root: &Path) -> StorageUsage {
    let mut breakdown = StorageBreakdown::default();

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let category = classify_storage_entry(&name);

            if entry_path.is_dir() {
                walk_storage_dir(&entry_path, category, &mut breakdown);
            } else if let Ok(meta) = fs::metadata(&entry_path) {
                breakdown.total += meta.len();
            }
        }
    }

    let accounted = breakdown.clients
        + breakdown.libraries
        + breakdown.natives
        + breakdown.assets
        + breakdown.java;

    StorageUsage {
        clients: breakdown.clients,
        libraries: breakdown.libraries,
        natives: breakdown.natives,
        assets: breakdown.assets,
        java: breakdown.java,
        other: breakdown.total.saturating_sub(accounted),
        total: breakdown.total,
    }
}

struct StorageUsageCache {
    root: PathBuf,
    captured_at: Instant,
    usage: StorageUsage,
}

const STORAGE_USAGE_CACHE_TTL: Duration = Duration::from_secs(30);

static STORAGE_USAGE_CACHE: LazyLock<Mutex<Option<StorageUsageCache>>> =
    LazyLock::new(|| Mutex::new(None));

#[tauri::command]
pub async fn get_storage_usage(force: Option<bool>) -> StorageUsage {
    let force = force.unwrap_or(false);
    let root = DATA.root_dir.lock().unwrap().clone();

    if !force {
        if let Ok(cache) = STORAGE_USAGE_CACHE.lock() {
            if let Some(cached) = cache.as_ref() {
                if cached.root == root && cached.captured_at.elapsed() < STORAGE_USAGE_CACHE_TTL {
                    return cached.usage.clone();
                }
            }
        }
    }

    let root_for_scan = root.clone();
    let usage = tokio::task::spawn_blocking(move || compute_storage_usage(&root_for_scan))
        .await
        .unwrap_or(StorageUsage {
            clients: 0,
            libraries: 0,
            natives: 0,
            assets: 0,
            java: 0,
            other: 0,
            total: 0,
        });

    if let Ok(mut cache) = STORAGE_USAGE_CACHE.lock() {
        *cache = Some(StorageUsageCache {
            root,
            captured_at: Instant::now(),
            usage: usage.clone(),
        });
    }

    usage
}

#[tauri::command]
pub fn get_launch_history(state: State<'_, AppState>) -> Vec<LaunchEntry> {
    state.launch_history().entries.clone()
}

#[tauri::command]
pub fn clear_launch_history(state: State<'_, AppState>) -> Result<(), String> {
    state.launch_history().clear();
    Ok(())
}

#[tauri::command]
pub fn record_launch(
    state: State<'_, AppState>,
    client_id: u32,
    client_name: String,
    client_version: String,
    account_name: Option<String>,
) -> Result<(), String> {
    let launched_at = chrono::Utc::now().to_rfc3339();
    let entry = LaunchEntry {
        client_id,
        client_name,
        client_version,
        launched_at,
        account_name,
    };
    state.launch_history().record(entry);
    Ok(())
}
