use crate::core::storage::data::DATA;
use crate::core::utils::globals::{SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::log_debug;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::thread;

const EVENT_ENDPOINT: &str = "/rest/v1/telemetry_events";
const ANON_ID_SALT: &str = "collapse-telemetry-v1";

pub struct Analytics;

impl Analytics {
    pub fn send_start_analytics() {
        if !crate::core::storage::settings::SETTINGS
            .lock()
            .is_ok_and(|s| s.optional_telemetry.value)
        {
            return;
        }

        Self::send_event("loader_launch", None, None, None, None, None);
    }

    pub fn send_client_analytics(
        client_id: u32,
        client_name: &str,
        client_version: &str,
        token: &str,
    ) {
        Self::send_event(
            "client_launch",
            Some(client_id),
            Some(client_name),
            Some(client_version),
            None,
            Some(token),
        );
    }

    pub fn send_client_download_analytics(
        client_id: u32,
        client_name: &str,
        client_version: &str,
        token: &str,
    ) {
        Self::send_event(
            "client_download",
            Some(client_id),
            Some(client_name),
            Some(client_version),
            None,
            Some(token),
        );
    }

    pub fn send_server_join_analytics(server_host: &str, token: &str) {
        Self::send_event(
            "server_join",
            None,
            None,
            None,
            Some(server_host),
            Some(token),
        );
    }

    fn send_event(
        event_type: &str,
        client_id: Option<u32>,
        client_name: Option<&str>,
        client_version: Option<&str>,
        server_host: Option<&str>,
        token: Option<&str>,
    ) {
        let event_type = event_type.to_string();
        let client_name = client_name.map(str::to_string);
        let client_version = client_version.map(str::to_string);
        let server_host = server_host.map(str::to_string);
        let anon_id = Self::anonymous_id(token);

        thread::spawn(move || {
            let payload = json!({
                "event_type": event_type.clone(),
                "anon_id": anon_id,
                "app_version": env!("CARGO_PKG_VERSION"),
                "os": std::env::consts::OS,
                "client_id": client_id,
                "client_name": client_name,
                "client_version": client_version,
                "server_host": server_host,
            });

            let url = format!("{}{}", SUPABASE_URL.as_str(), EVENT_ENDPOINT);
            let client = super::create_blocking_client(std::time::Duration::from_secs(10));

            match client
                .post(&url)
                .header("apikey", SUPABASE_ANON_KEY.as_str())
                .header(
                    "Authorization",
                    format!("Bearer {}", SUPABASE_ANON_KEY.as_str()),
                )
                .header("Prefer", "return=minimal")
                .json(&payload)
                .send()
            {
                Ok(response) if !response.status().is_success() => {
                    log_debug!(
                        "Telemetry {} rejected with HTTP {}",
                        event_type,
                        response.status()
                    );
                }
                Ok(_) => {}
                Err(e) => log_debug!("Failed to send {} telemetry: {}", event_type, e),
            }
        });
    }

    fn anonymous_id(token: Option<&str>) -> String {
        let token = token.unwrap_or("").trim();
        if !token.is_empty() && token != "0" {
            return Self::hash(&format!("{}:{}", ANON_ID_SALT, token));
        }
        Self::install_id()
    }

    fn hash(value: &str) -> String {
        Sha256::digest(value.as_bytes())
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect()
    }

    fn install_id() -> String {
        let path = DATA
            .root_dir
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .join("telemetry_id");

        if let Ok(existing) = std::fs::read_to_string(&path) {
            let id = existing.trim();
            if !id.is_empty() {
                return id.to_string();
            }
        }

        let id = format!("{:016x}", rand::random::<u64>());
        let _ = std::fs::write(&path, &id);
        id
    }
}
