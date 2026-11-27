use std::{
    collections::HashMap,
    path::{Path, PathBuf, MAIN_SEPARATOR},
    sync::{Arc, Mutex},
};

use chrono::{DateTime, Utc};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tokio::sync::Semaphore;

use crate::core::clients::manager::ClientManager;
use crate::core::storage::data::{Data, DATA};
use crate::core::utils::{
    globals::{
        CUSTOM_CLIENTS_FOLDER, FILE_EXTENSION, IS_AARCH64, IS_LINUX, IS_MACOS, IS_WINDOWS,
        JDK21_FOLDER, JDK25_FOLDER, JDK8_FOLDER, LIBRARIES_LEGACY_FOLDER, LIBRARIES_LEGACY_ZIP,
        LIBRARIES_VA1_8_9_FOLDER, LIBRARIES_VA1_8_9_VIA511_FOLDER, LIBRARIES_VA1_8_9_VIA511_ZIP,
        LIBRARIES_VA1_8_9_VIA53_FOLDER, LIBRARIES_VA1_8_9_VIA53_ZIP,
        LIBRARIES_VA1_8_9_VIA57_FOLDER, LIBRARIES_VA1_8_9_VIA57_ZIP, LIBRARIES_VA1_8_9_ZIP,
        MINECRAFT_VERSIONS_FOLDER, MODS_FOLDER,
    },
    process,
};
use crate::{log_error, log_info};

mod launch;
pub(crate) mod requirements;

pub static CLIENT_LOGS: std::sync::LazyLock<Mutex<HashMap<u32, Vec<String>>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

static RUNNING_CLIENT_COUNTS: std::sync::LazyLock<Mutex<HashMap<(bool, u32), usize>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));
#[allow(clippy::type_complexity)]
static RUNNING_CLIENT_PIDS: std::sync::LazyLock<Mutex<HashMap<(bool, u32), Vec<u32>>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

pub static REQUIREMENTS_DOWNLOADING: std::sync::LazyLock<Mutex<bool>> =
    std::sync::LazyLock::new(|| Mutex::new(false));

pub static REQUIREMENTS_SEMAPHORE: std::sync::LazyLock<Arc<Semaphore>> =
    std::sync::LazyLock::new(|| Arc::new(Semaphore::new(1)));

const MAX_CLIENT_LOG_LINES: usize = 5000;

fn sanitize_version_for_paths(version: &str) -> String {
    version.trim().replace(['/', '\\'], "_").replace(' ', "_")
}

fn is_minecraft_version_dir_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    (2..=3).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

pub(crate) fn parse_minecraft_version(version: &str) -> Result<Version, semver::Error> {
    let trimmed = version.trim();

    if let Ok(parsed) = Version::parse(trimmed) {
        return Ok(parsed);
    }

    let mut padded = String::with_capacity(trimmed.len() + 4);
    for (index, part) in trimmed.split('.').enumerate() {
        if index > 0 {
            padded.push('.');
        }
        padded.push_str(part);
    }
    while padded.split('.').count() < 3 {
        padded.push_str(".0");
    }

    Version::parse(&padded)
}

fn resolve_asset_index(semver: &Version) -> String {
    if semver.major == 26 {
        if semver.minor <= 1 {
            return "30".to_string();
        }
        return "32".to_string();
    }
    format!("{}.{}", semver.major, semver.minor)
}

fn collect_jars_recursive(dir: &Path, skip_root_mc_version_dirs: bool) -> Vec<PathBuf> {
    let mut jars = Vec::new();
    if !dir.exists() {
        return jars;
    }

    let mut dirs_to_visit = vec![(dir.to_path_buf(), 0)];
    const MAX_DEPTH: usize = 15;

    while let Some((current_dir, depth)) = dirs_to_visit.pop() {
        if depth >= MAX_DEPTH {
            continue;
        }

        let Ok(entries) = std::fs::read_dir(&current_dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if skip_root_mc_version_dirs && current_dir == dir {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if is_minecraft_version_dir_name(name) {
                            continue;
                        }
                    }
                }
                dirs_to_visit.push((path, depth + 1));
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
            {
                let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

                // Filter by platform (only for natives)
                let is_native = filename.contains("natives");
                let should_include = if is_native {
                    if IS_WINDOWS {
                        !filename.contains("-linux") && !filename.contains("-macos")
                    } else if IS_LINUX {
                        !filename.contains("-windows") && !filename.contains("-macos")
                    } else if IS_MACOS {
                        !filename.contains("-windows") && !filename.contains("-linux")
                    } else {
                        true
                    }
                } else {
                    true
                };

                if should_include {
                    jars.push(path);
                }
            }
        }
    }
    jars.sort();
    jars
}

fn dir_has_any_jars(dir: &Path, skip_root_mc_version_dirs: bool) -> bool {
    let jars = collect_jars_recursive(dir, skip_root_mc_version_dirs);
    !jars.is_empty()
}

pub(crate) fn add_log_line(client_id: u32, line: String) {
    if let Ok(mut logs) = CLIENT_LOGS.lock() {
        if let Some(client_logs) = logs.get_mut(&client_id) {
            client_logs.push(line);
            if client_logs.len() > MAX_CLIENT_LOG_LINES {
                let to_remove = client_logs.len() - MAX_CLIENT_LOG_LINES;
                client_logs.drain(0..to_remove);
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Meta {
    pub is_new: bool,
    pub is_fabric: bool,
    pub is_forge: bool,
    pub asset_index: String,
    pub installed: bool,
    pub is_custom: bool,
    pub size: u64,
    pub viaversion: Option<String>,
    pub java_version: Option<String>,
    pub lwjgl_version: Option<String>,
}

impl Meta {
    pub fn new(
        version: &str,
        filename: &str,
        client_type: &ClientType,
        viaversion: Option<String>,
        java_version: Option<String>,
        lwjgl_version: Option<String>,
    ) -> Self {
        let semver = parse_minecraft_version(version).unwrap_or_else(|err| {
            log_error!("Failed to parse version '{}': {}", version, err);
            Version::new(1, 16, 5)
        });

        let asset_index = resolve_asset_index(&semver);
        let is_new_version = semver.minor >= 16 || semver.major > 1;
        let is_fabric = *client_type == ClientType::Fabric || filename.contains("fabric/");
        let is_forge = *client_type == ClientType::Forge || filename.contains("forge/");

        let jar_path = match client_type {
            ClientType::Fabric | ClientType::Forge => {
                let jar_basename = Path::new(filename)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(filename);
                DATA.root_dir
                    .lock()
                    .unwrap()
                    .join(Data::get_filename(filename))
                    .join(MODS_FOLDER)
                    .join(jar_basename)
            }
            ClientType::Default => {
                if filename.contains("fabric/") || filename.contains("forge/") {
                    let jar_basename = Path::new(filename)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(filename);
                    DATA.root_dir
                        .lock()
                        .unwrap()
                        .join(Data::get_filename(filename))
                        .join(MODS_FOLDER)
                        .join(jar_basename)
                } else {
                    DATA.get_local(&format!(
                        "{}{}{}",
                        Data::get_filename(filename),
                        MAIN_SEPARATOR,
                        filename
                    ))
                }
            }
        };

        Self {
            is_new: is_new_version,
            asset_index,
            installed: jar_path.exists(),
            is_custom: false,
            is_fabric,
            is_forge,
            size: 0,
            viaversion,
            java_version,
            lwjgl_version,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub enum ClientType {
    #[serde(rename = "default")]
    #[default]
    Default,
    #[serde(rename = "fabric")]
    Fabric,
    #[serde(rename = "forge")]
    Forge,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Client {
    pub id: u32,
    pub name: String,
    pub version: String,
    pub filename: String,
    pub md5_hash: String,
    pub main_class: String,
    pub show: bool,
    pub working: bool,
    #[serde(default)]
    pub insecure: bool,
    pub launches: u32,
    pub downloads: u32,
    #[serde(default)]
    pub rating_avg: Option<f32>,
    #[serde(default)]
    pub rating_count: Option<u32>,
    #[serde(default)]
    pub size: u64,
    #[serde(default = "default_meta")]
    pub meta: Meta,
    #[serde(default)]
    pub dependencies: Option<Vec<Requirement>>,
    #[serde(default)]
    pub client_type: ClientType,
    #[serde(default = "default_created_at")]
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub java_args: Option<String>,
    #[serde(default)]
    pub libraries_path: Option<String>,
    #[serde(default)]
    pub natives_path: Option<String>,
    #[serde(default)]
    pub viaversion: Option<String>,
    #[serde(default)]
    pub java_version: Option<String>,
    #[serde(default)]
    pub no_agents: bool,
    #[serde(default)]
    pub lwjgl_version: Option<String>,
    #[serde(default, alias = "no_fabric_api")]
    pub disable_fabric_api: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    name: String,
    md5_hash: Option<String>,
    size: Option<u64>,
}

fn default_meta() -> Meta {
    Meta {
        is_new: false,
        is_fabric: false,
        is_forge: false,
        asset_index: String::new(),
        installed: false,
        is_custom: false,
        size: 0,
        viaversion: None,
        java_version: None,
        lwjgl_version: None,
    }
}

fn default_created_at() -> DateTime<Utc> {
    Utc::now()
}

pub struct LaunchOptions {
    pub app_handle: AppHandle,
    pub user_token: String,
    pub is_custom: bool,
}

impl LaunchOptions {
    pub fn new(app_handle: AppHandle, user_token: String, is_custom: bool) -> Self {
        Self {
            app_handle,
            user_token,
            is_custom,
        }
    }
}

impl Client {
    fn is_legacy_client(&self) -> bool {
        let semver =
            parse_minecraft_version(&self.version).unwrap_or_else(|_| Version::new(1, 12, 2));
        semver.major == 1 && semver.minor <= 12
    }

    fn uses_sub_libraries(&self) -> bool {
        if !self.is_legacy_client() {
            return false;
        }
        if self.client_type == ClientType::Forge || self.client_type == ClientType::Fabric {
            return false;
        }
        match parse_minecraft_version(&self.version) {
            Ok(v) => v.major == 1 && v.minor == 8 && v.patch == 9,
            Err(_) => self.version == "1.8.9",
        }
    }

    pub(crate) fn uses_modern_libraries(&self) -> bool {
        if self.client_type != ClientType::Default || self.is_legacy_client() {
            return false;
        }
        match parse_minecraft_version(&self.version) {
            Ok(v) => v.major > 1 || v.minor >= 21,
            Err(_) => self.version.contains("1.21"),
        }
    }

    fn via_version_normalized(&self) -> String {
        let v = self.meta.viaversion.as_deref().unwrap_or("5.9.1");
        match v {
            "5.3.0" | "5.7.1" | "5.9.1" | "5.11.0" => v.to_string(),
            _ => "5.9.1".to_string(),
        }
    }

    pub(crate) fn wants_lwjgl336(&self) -> bool {
        self.version == "1.16.5" && self.meta.lwjgl_version.as_deref() == Some("3.3.6")
    }

    pub(crate) fn lwjgl336_natives_requirement(&self) -> Option<(&'static str, &'static str)> {
        if !self.wants_lwjgl336() {
            return None;
        }

        if IS_LINUX {
            Some((
                crate::core::utils::globals::NATIVES_LWJGL336_LINUX_ZIP,
                crate::core::utils::globals::NATIVES_LWJGL336_LINUX_FOLDER,
            ))
        } else if IS_MACOS {
            if IS_AARCH64 {
                Some((
                    crate::core::utils::globals::NATIVES_LWJGL336_MACOS_ARM64_ZIP,
                    crate::core::utils::globals::NATIVES_LWJGL336_MACOS_ARM64_FOLDER,
                ))
            } else {
                Some((
                    crate::core::utils::globals::NATIVES_LWJGL336_MACOS_X64_ZIP,
                    crate::core::utils::globals::NATIVES_LWJGL336_MACOS_X64_FOLDER,
                ))
            }
        } else {
            Some((
                crate::core::utils::globals::NATIVES_LWJGL336_WINDOWS_ZIP,
                crate::core::utils::globals::NATIVES_LWJGL336_WINDOWS_FOLDER,
            ))
        }
    }

    fn sub_libraries_folder(&self) -> &'static str {
        if self.uses_sub_libraries() {
            match self.via_version_normalized().as_str() {
                "5.3.0" => LIBRARIES_VA1_8_9_VIA53_FOLDER,
                "5.7.1" => LIBRARIES_VA1_8_9_VIA57_FOLDER,
                "5.9.1" => LIBRARIES_VA1_8_9_FOLDER,
                "5.11.0" => LIBRARIES_VA1_8_9_VIA511_FOLDER,
                _ => LIBRARIES_VA1_8_9_FOLDER,
            }
        } else {
            LIBRARIES_LEGACY_FOLDER
        }
    }

    fn sub_libraries_zip(&self) -> &'static str {
        if self.uses_sub_libraries() {
            match self.via_version_normalized().as_str() {
                "5.3.0" => LIBRARIES_VA1_8_9_VIA53_ZIP,
                "5.7.1" => LIBRARIES_VA1_8_9_VIA57_ZIP,
                "5.9.1" => LIBRARIES_VA1_8_9_ZIP,
                "5.11.0" => LIBRARIES_VA1_8_9_VIA511_ZIP,
                _ => LIBRARIES_VA1_8_9_ZIP,
            }
        } else {
            LIBRARIES_LEGACY_ZIP
        }
    }

    fn client_base_folder(&self) -> PathBuf {
        let root = DATA.root_dir.lock().unwrap();

        if self.meta.is_custom {
            root.join(CUSTOM_CLIENTS_FOLDER).join(&self.name)
        } else {
            root.join(Data::get_filename(&self.filename))
        }
    }

    fn jar_basename(&self) -> &str {
        Path::new(&self.filename)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&self.filename)
    }

    fn wants_jdk8(&self) -> bool {
        if let Some(v) = self.meta.java_version.as_deref() {
            return v == "8";
        }
        self.client_type == ClientType::Forge || self.is_legacy_client()
    }

    /// Whether the client should run on the bundled JDK 25.
    ///
    /// Minecraft 26.x requires Java 25; the selection can be overridden
    /// per-client via `java_version`.
    fn wants_jdk25(&self) -> bool {
        if let Some(v) = self.meta.java_version.as_deref() {
            return v == "25";
        }
        match parse_minecraft_version(&self.version) {
            Ok(v) => v.major >= 26,
            Err(_) => false,
        }
    }

    fn jdk_folder_name(&self) -> &'static str {
        if self.wants_jdk25() {
            JDK25_FOLDER
        } else if self.wants_jdk8() {
            JDK8_FOLDER
        } else {
            JDK21_FOLDER
        }
    }

    fn jdk_zip_name(&self) -> String {
        if self.wants_jdk25() {
            format!("misc/{JDK25_FOLDER}.zip")
        } else if self.wants_jdk8() {
            format!("misc/{JDK8_FOLDER}.zip")
        } else {
            format!("misc/{JDK21_FOLDER}.zip")
        }
    }

    fn java_executable_path(&self) -> PathBuf {
        DATA.root_dir
            .lock()
            .unwrap()
            .join(self.jdk_folder_name())
            .join("bin")
            .join(format!("java{FILE_EXTENSION}"))
    }

    pub fn get_launch_paths(&self) -> Result<(PathBuf, PathBuf), String> {
        if self.meta.is_custom {
            let folder = self.client_base_folder();
            let jar = folder.join(&self.filename);
            return Ok((folder, jar));
        }

        let folder = self.client_base_folder();

        match self.client_type {
            ClientType::Forge | ClientType::Fabric => Ok((
                folder.clone(),
                folder.join(MODS_FOLDER).join(self.jar_basename()),
            )),
            ClientType::Default => {
                if self.filename.contains("fabric/") {
                    Ok((
                        folder.clone(),
                        folder.join(MODS_FOLDER).join(self.jar_basename()),
                    ))
                } else {
                    Ok((folder.clone(), folder.join(self.jar_basename())))
                }
            }
        }
    }

    fn get_minecraft_jar_path(&self) -> PathBuf {
        if self.meta.is_custom && self.client_type == ClientType::Default {
            return self.client_base_folder().join(&self.filename);
        }

        let safe_ver = sanitize_version_for_paths(&self.version);
        let root = DATA.root_dir.lock().unwrap();
        root.join(MINECRAFT_VERSIONS_FOLDER)
            .join(match self.client_type {
                ClientType::Fabric => format!("fabric_{}.jar", safe_ver),
                ClientType::Forge => format!("forge_{}.jar", safe_ver),
                ClientType::Default => format!("{}.jar", safe_ver),
            })
    }

    pub fn get_running_clients(manager: &Arc<Mutex<ClientManager>>) -> Vec<Self> {
        let clients = manager
            .lock()
            .ok()
            .map(|manager| manager.clients.clone())
            .unwrap_or_default();

        process::filter_running(clients, |client| &client.filename)
    }

    pub fn register_running_process(client_id: u32, process_id: Option<u32>, is_custom: bool) {
        let key = (is_custom, client_id);
        if let Ok(mut running) = RUNNING_CLIENT_COUNTS.lock() {
            *running.entry(key).or_default() += 1;
        }
        if let Some(process_id) = process_id {
            if let Ok(mut running) = RUNNING_CLIENT_PIDS.lock() {
                running.entry(key).or_default().push(process_id);
            }
        }
    }

    pub fn unregister_running_process(client_id: u32, process_id: Option<u32>, is_custom: bool) {
        let key = (is_custom, client_id);
        if let Ok(mut running) = RUNNING_CLIENT_COUNTS.lock() {
            if let Some(count) = running.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    running.remove(&key);
                }
            }
        }
        if let Some(process_id) = process_id {
            if let Ok(mut running) = RUNNING_CLIENT_PIDS.lock() {
                if let Some(process_ids) = running.get_mut(&key) {
                    process_ids.retain(|pid| *pid != process_id);
                    if process_ids.is_empty() {
                        running.remove(&key);
                    }
                }
            }
        }
    }

    pub fn get_tracked_running_client_ids(is_custom: bool) -> Vec<u32> {
        RUNNING_CLIENT_COUNTS
            .lock()
            .map(|running| {
                running
                    .keys()
                    .filter_map(|(custom, id)| (*custom == is_custom).then_some(*id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_tracked_running_process_ids(client_id: u32, is_custom: bool) -> Vec<u32> {
        RUNNING_CLIENT_PIDS
            .lock()
            .ok()
            .and_then(|running| running.get(&(is_custom, client_id)).cloned())
            .unwrap_or_default()
    }

    pub fn get_client_folder(&self) -> Result<PathBuf, String> {
        let (folder, _) = self.get_launch_paths()?;
        Ok(folder)
    }

    pub fn stop(&self) -> Result<(), String> {
        let process_ids = Self::get_tracked_running_process_ids(self.id, false);
        if process_ids.is_empty() {
            return process::stop_process_by_filename(&self.filename, &self.name);
        }

        let mut stopped = false;
        for process_id in process_ids {
            stopped |= process::kill_process(&process_id.to_string(), &self.name)?;
        }

        if stopped {
            Ok(())
        } else {
            process::stop_process_by_filename(&self.filename, &self.name)
        }
    }

    fn mark_installed(&self, manager: &Arc<Mutex<ClientManager>>, installed: bool) {
        ClientManager::get_client(manager, self.id, |c| {
            c.meta.installed = installed;
        });
    }

    pub fn remove_installation(&self, manager: &Arc<Mutex<ClientManager>>) -> Result<(), String> {
        let (_, jar_path) = self.get_launch_paths()?;

        if jar_path.exists() {
            log_info!("Deleting jar: {}", jar_path.display());
            std::fs::remove_file(&jar_path).map_err(|e| e.to_string())?;
        }

        if self.client_type == ClientType::Forge {
            let mc_jar = self.get_minecraft_jar_path();
            if mc_jar.exists() {
                let _ = std::fs::remove_file(mc_jar);
            }
        }

        self.mark_installed(manager, false);
        Ok(())
    }
}
