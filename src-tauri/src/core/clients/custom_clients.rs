use crate::core::{
    clients::client::{Client, ClientType, Meta},
    storage::custom_clients::CUSTOM_CLIENT_MANAGER,
    utils::process,
};
use crate::{log_debug, log_error};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CustomClient {
    pub id: u32,
    pub name: String,
    pub version: String,
    pub filename: String,
    pub file_path: PathBuf,
    pub main_class: String,
    pub created_at: String,
    pub is_installed: bool,
    pub launches: u32,
    pub insecure: bool,
    pub java_path: Option<String>,
    pub java_args: Option<String>,
    pub libraries_path: Option<String>,
    pub natives_path: Option<String>,
    pub client_type: ClientType,
    #[serde(default)]
    pub viaversion: Option<String>,
    #[serde(default)]
    pub java_version: Option<String>,
    #[serde(default)]
    pub no_agents: bool,
    #[serde(default)]
    pub lwjgl_version: Option<String>,
}

impl CustomClient {
    pub fn new(
        id: u32,
        name: String,
        version: String,
        filename: String,
        file_path: PathBuf,
        main_class: String,
    ) -> Self {
        Self {
            id,
            name,
            version,
            filename,
            file_path,
            main_class,
            created_at: chrono::Utc::now().to_rfc3339(),
            is_installed: false,
            launches: 0,
            insecure: false,
            java_path: None,
            java_args: None,
            libraries_path: None,
            natives_path: None,
            client_type: ClientType::Default,
            viaversion: None,
            java_version: None,
            no_agents: false,
            lwjgl_version: None,
        }
    }

    pub fn to_client(&self) -> Client {
        let mut meta = Meta::new(
            &self.version,
            &self.filename,
            &self.client_type,
            None,
            self.java_version.clone(),
            self.lwjgl_version.clone(),
        );
        meta.installed = self.is_installed;
        meta.is_custom = true;
        meta.size = 0;
        meta.viaversion = None;

        Client {
            id: self.id,
            name: self.name.clone(),
            version: self.version.clone(),
            filename: self.filename.clone(),
            md5_hash: String::new(),
            main_class: self.main_class.clone(),
            show: true,
            working: true,
            insecure: self.insecure,
            launches: self.launches,
            downloads: 0,
            rating_avg: None,
            rating_count: None,
            size: 0,
            dependencies: None,
            client_type: self.client_type.clone(),
            created_at: chrono::Utc::now(),
            meta,
            java_path: self.java_path.clone(),
            java_args: self.java_args.clone(),
            libraries_path: self.libraries_path.clone(),
            natives_path: self.natives_path.clone(),
            viaversion: self.viaversion.clone(),
            java_version: self.java_version.clone(),
            no_agents: self.no_agents,
            lwjgl_version: self.lwjgl_version.clone(),
            disable_fabric_api: false,
        }
    }

    pub fn validate_file(&self) -> Result<(), String> {
        log_debug!(
            "Validating file for custom client '{}' at path: {}",
            self.name,
            self.file_path.display()
        );
        if !self.file_path.exists() {
            let err_msg = format!("File {} does not exist", self.file_path.display());
            log_error!("Validation failed for '{}': {}", self.name, err_msg);
            return Err(err_msg);
        }

        if !self.file_path.is_file() {
            let err_msg = format!("Path {} is not a file", self.file_path.display());
            log_error!("Validation failed for '{}': {}", self.name, err_msg);
            return Err(err_msg);
        }

        let extension = self
            .file_path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("");

        if extension != "jar" {
            let err_msg = "File must be a .jar file".to_string();
            log_error!("Validation failed for '{}': {}", self.name, err_msg);
            return Err(err_msg);
        }

        log_debug!(
            "File validation successful for custom client '{}'",
            self.name
        );
        Ok(())
    }

    pub fn get_running_custom_clients() -> Vec<Self> {
        let custom_clients = CUSTOM_CLIENT_MANAGER
            .lock()
            .ok()
            .map(|manager| manager.clients.clone())
            .unwrap_or_default();

        process::filter_running(custom_clients, |client| &client.filename)
    }

    pub fn stop(&self) -> Result<(), String> {
        let process_ids = Client::get_tracked_running_process_ids(self.id, true);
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

    pub fn resolve_libraries_dir(&self) -> PathBuf {
        self.libraries_path
            .as_deref()
            .filter(|p| !p.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let root = crate::core::storage::data::DATA
                    .root_dir
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                match self.client_type {
                    ClientType::Fabric => {
                        root.join(crate::core::utils::globals::LIBRARIES_FABRIC_FOLDER)
                    }
                    ClientType::Forge => {
                        root.join(crate::core::utils::globals::LIBRARIES_LEGACY_FOLDER)
                    }
                    ClientType::Default
                        if self.version.contains("1.8") || self.version.contains("1.7") =>
                    {
                        root.join(crate::core::utils::globals::LIBRARIES_LEGACY_FOLDER)
                    }
                    _ => root.join(crate::core::utils::globals::LIBRARIES_FOLDER),
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::CustomClient;
    use std::path::PathBuf;

    #[test]
    fn custom_client_resolves_libraries_dir_override() {
        let mut client = CustomClient::new(
            1,
            "Test Client".to_string(),
            "1.20.1".to_string(),
            "test.jar".to_string(),
            PathBuf::from("/tmp/test.jar"),
            "net.minecraft.client.main.Main".to_string(),
        );

        client.libraries_path = Some("/tmp/custom-libs".to_string());

        assert_eq!(
            client.resolve_libraries_dir(),
            PathBuf::from("/tmp/custom-libs")
        );
    }
}
