use crate::{
    core::{
        storage::data::Data,
        utils::globals::{GITHUB_REPO_NAME, GITHUB_REPO_OWNER},
    },
    log_debug, log_error, log_info, log_warn,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::cmp::Ordering;

#[derive(Debug, Serialize, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub assets: Vec<GitHubAsset>,
    pub published_at: String,
    pub prerelease: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChangelogEntry {
    pub version: String,
    pub changes: Vec<ChangeItem>,
    pub date: String,
    pub highlights: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Feature,
    Improvement,
    Bugfix,
    Other,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChangeItem {
    pub category: Category,
    pub description_key: String,
    pub icon: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub download_url: String,
    pub changelog: Vec<ChangelogEntry>,
    pub translations: Option<JsonValue>,
    pub release_date: String,
    pub is_critical: bool,
}

pub(crate) fn parse_version(version: &str) -> Result<(u32, u32, u32), String> {
    let version = version.trim_start_matches('v');
    let version = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = version.split('.').collect();

    if parts.len() != 3 {
        return Err("Invalid version format".to_string());
    }

    let major = parse_version_component(parts[0], "major")?;
    let minor = parse_version_component(parts[1], "minor")?;
    let patch = parse_version_component(parts[2], "patch")?;

    Ok((major, minor, patch))
}

pub(crate) fn parse_version_component(component: &str, label: &str) -> Result<u32, String> {
    component
        .parse::<u32>()
        .map_err(|_| format!("Invalid {label} version"))
}

pub(crate) fn compare_versions(v1: &str, v2: &str) -> Result<Ordering, String> {
    let (major1, minor1, patch1) = parse_version(v1)?;
    let (major2, minor2, patch2) = parse_version(v2)?;

    match major1.cmp(&major2) {
        Ordering::Equal => match minor1.cmp(&minor2) {
            Ordering::Equal => Ok(patch1.cmp(&patch2)),
            other => Ok(other),
        },
        other => Ok(other),
    }
}

pub(crate) fn truncate_str(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(max).collect();
        format!(
            "{}...<truncated {} chars>",
            truncated,
            s.chars().count() - max
        )
    }
}

fn build_github_release_url() -> String {
    if std::env::var("LOCAL_UPDATER_URL").unwrap_or_default() == "true" {
        log_debug!("Using local updater URL for development");
        "http://127.0.0.1:8000/repos/dest4590/CollapseLoader/releases/latest".to_string()
    } else {
        format!(
            "https://api.github.com/repos/{GITHUB_REPO_OWNER}/{GITHUB_REPO_NAME}/releases/latest"
        )
    }
}

async fn fetch_latest_release() -> Result<GitHubRelease, String> {
    let client = reqwest::Client::new();
    let url = build_github_release_url();
    log_debug!("Fetching latest release from: {}", url);

    let response = client
        .get(&url)
        .header("User-Agent", "CollapseLoader-Updater")
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|e| {
            log_warn!("Failed to fetch releases from GitHub API: {}", e);
            format!("Failed to fetch releases: {e}")
        })?;

    if !response.status().is_success() {
        log_warn!(
            "GitHub API returned non-success status: {}",
            response.status()
        );
        return Err(format!("GitHub API error: {}", response.status()));
    }

    response.json().await.map_err(|e| {
        log_warn!("Failed to parse release data from GitHub API: {}", e);
        format!("Failed to parse release data: {e}")
    })
}

fn select_download_asset(assets: &[GitHubAsset], extensions: &[&str]) -> Option<String> {
    assets
        .iter()
        .find(|asset| {
            extensions
                .iter()
                .any(|ext| Data::has_extension(&asset.name, ext))
        })
        .map(|asset| asset.browser_download_url.clone())
}

#[cfg(target_os = "windows")]
fn select_download_url(assets: &[GitHubAsset]) -> String {
    let running_portable = std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
        })
        .is_some_and(|name| name.contains("portable"));

    if running_portable {
        if let Some(portable) = assets.iter().find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            name.contains("portable") && Data::has_extension(&asset.name, "exe")
        }) {
            return portable.browser_download_url.clone();
        }
    }

    if let Some(msi) = select_download_asset(assets, &["msi"]) {
        return msi;
    }

    let setup = assets.iter().find(|asset| {
        let name = asset.name.to_ascii_lowercase();
        Data::has_extension(&asset.name, "exe")
            && (name.contains("setup") || name.contains("install"))
            && !name.contains("portable")
    });

    setup
        .or_else(|| {
            assets
                .iter()
                .find(|asset| !asset.name.to_ascii_lowercase().contains("portable"))
        })
        .or_else(|| assets.first())
        .map(|asset| asset.browser_download_url.clone())
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn select_download_url(assets: &[GitHubAsset]) -> String {
    select_download_asset(assets, &["dmg"])
        .or_else(|| select_download_asset(assets, &["zip"]))
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn select_download_url(assets: &[GitHubAsset]) -> String {
    select_download_asset(assets, &linux_asset_extensions()).unwrap_or_default()
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn select_download_url(_assets: &[GitHubAsset]) -> String {
    String::new()
}

#[cfg(target_os = "linux")]
fn linux_asset_extensions() -> Vec<&'static str> {
    if running_as_appimage() {
        return vec!["AppImage"];
    }

    if command_exists("dpkg") {
        vec!["deb", "AppImage"]
    } else if command_exists("rpm") {
        vec!["rpm", "AppImage"]
    } else {
        vec!["AppImage", "deb", "rpm"]
    }
}

#[cfg(target_os = "linux")]
fn running_as_appimage() -> bool {
    if std::env::var_os("APPIMAGE").is_some_and(|value| !value.is_empty()) {
        return true;
    }

    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.extension()
                .map(|ext| ext.to_string_lossy().to_string())
        })
        .is_some_and(|ext| ext.eq_ignore_ascii_case("AppImage"))
}

#[cfg(target_os = "linux")]
fn command_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}

fn parse_release_changelog(body: &str) -> (Vec<ChangelogEntry>, Option<JsonValue>) {
    if let Some(content) = extract_changelog_json_block(body) {
        match parse_changelog_and_translations(&content) {
            Ok((changelog, translations)) => (changelog, translations),
            Err(e) => {
                log_debug!(
                    "Changelog block parsing failed: {}. Block content (truncated): {}",
                    e,
                    truncate_str(&content, 512)
                );
                Default::default()
            }
        }
    } else {
        log_debug!(
            "No changelog JSON block found in release notes. Release body (truncated): {}",
            truncate_str(body, 512)
        );
        Default::default()
    }
}

fn is_critical_release(body: &str) -> bool {
    let body_lower = body.to_lowercase();
    body_lower.contains("security") || body_lower.contains("critical")
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION");
    log_info!("Checking for updates. Current version: {}", current_version);

    let release = fetch_latest_release().await?;
    let (parsed_changelog, parsed_translations) = parse_release_changelog(&release.body);

    if release.prerelease {
        log_info!("Latest release is a prerelease, skipping update check.");
        return Ok(UpdateInfo {
            available: false,
            current_version: current_version.to_string(),
            latest_version: release.tag_name.clone(),
            release_notes: release.body.clone(),
            download_url: String::new(),
            changelog: parsed_changelog,
            translations: parsed_translations,
            release_date: release.published_at,
            is_critical: is_critical_release(&release.body),
        });
    }

    let latest_version = release.tag_name.trim_start_matches('v');

    let is_newer = match compare_versions(current_version, latest_version) {
        Ok(Ordering::Less) => true,
        Ok(_) => false,
        Err(e) => {
            log_warn!("Failed to compare versions: {}", e);
            false
        }
    };

    if is_newer {
        log_info!("A new version is available: {}", release.tag_name);
    } else {
        log_info!("Update check complete: Up to date ({})", release.tag_name);
    }

    let download_url = select_download_url(&release.assets);

    if download_url.is_empty() {
        #[cfg(target_os = "windows")]
        log_warn!("No MSI or EXE asset found for release");
        #[cfg(target_os = "macos")]
        log_warn!("No DMG or ZIP asset found for release");
        #[cfg(target_os = "linux")]
        log_warn!("No suitable Linux asset found for release");
    }

    Ok(UpdateInfo {
        available: is_newer,
        current_version: current_version.to_string(),
        latest_version: release.tag_name,
        release_notes: release.body.clone(),
        download_url,
        changelog: parsed_changelog,
        translations: parsed_translations,
        release_date: release.published_at,
        is_critical: is_critical_release(&release.body),
    })
}

#[tauri::command]
pub async fn download_and_install_update(download_url: String) -> Result<(), String> {
    log_info!("Starting update download and installation process.");
    if download_url.is_empty() {
        log_warn!("Update process aborted: No download URL provided.");
        return Err("No download URL provided".to_string());
    }

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    log_debug!("Downloading update from: {}", download_url);

    let response = client.get(&download_url).send().await.map_err(|e| {
        log_error!("Failed to download update: {}", e);
        format!("Failed to download update: {e}")
    })?;

    if !response.status().is_success() {
        log_error!("Update download failed with status: {}", response.status());
        return Err(format!(
            "Download failed with status: {}",
            response.status()
        ));
    }

    let bytes = response.bytes().await.map_err(|e| {
        log_error!("Failed to read update data from response: {}", e);
        format!("Failed to read update data: {e}")
    })?;

    log_debug!("Downloaded {} MB", bytes.len() / (1024 * 1024));

    let file_name = file_name_from_url(&download_url);
    let temp_file = std::env::temp_dir().join(&file_name);

    log_debug!("Writing update to temp file: {:?}", temp_file);

    std::fs::write(&temp_file, bytes).map_err(|e| {
        log_error!("Failed to write update file to temp directory: {}", e);
        format!("Failed to write update file: {e}")
    })?;

    install_update(&temp_file, &file_name)
}

pub(crate) fn file_name_from_url(download_url: &str) -> String {
    let without_fragment = download_url
        .split(['?', '#'])
        .next()
        .unwrap_or(download_url);
    let name = without_fragment
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(['/', '\\']);

    if name.is_empty() {
        "collapse-update".to_string()
    } else {
        name.to_string()
    }
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
fn schedule_exit() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(700));
        std::process::exit(0);
    });
}

#[cfg(target_os = "windows")]
fn escape_batch(value: &str) -> String {
    value.replace('%', "%%")
}

#[cfg(target_os = "windows")]
fn install_update(temp_file: &std::path::Path, file_name: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;

    let lower = file_name.to_ascii_lowercase();
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable: {e}"))?;
    let current_exe_name = current_exe
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "collapseloader.exe".to_string());
    let current_exe_path = current_exe.to_string_lossy().to_string();

    let asset_path = temp_file.to_string_lossy().to_string();
    let script_path = std::env::temp_dir().join("cl_update_and_restart.bat");

    let exe = escape_batch(&current_exe_name);
    let asset = escape_batch(&asset_path);
    let target = escape_batch(&current_exe_path);

    let launch_installed = r#"set "EXE_PATH=%ProgramFiles%\collapseloader\collapseloader.exe"
if not exist "%EXE_PATH%" call set "EXE_PATH=%%ProgramFiles(x86)%%\collapseloader\collapseloader.exe"
if not exist "%EXE_PATH%" set "EXE_PATH=%LocalAppData%\Programs\collapseloader\collapseloader.exe"
if exist "%EXE_PATH%" start "" "%EXE_PATH%""#;

    let script_content = if lower.ends_with(".msi") {
        format!(
            r#"@echo off
setlocal enabledelayedexpansion
:waitloop
tasklist /FI "IMAGENAME eq {exe}" | find /I "{exe}" >nul
if %ERRORLEVEL%==0 (
    timeout /t 1 >nul
    goto waitloop
)
msiexec /i "{asset}" /qn /norestart >nul 2>&1
{launch_installed}
del "{asset}" >nul 2>&1
exit
"#
        )
    } else if lower.ends_with(".exe") && lower.contains("portable") {
        format!(
            r#"@echo off
setlocal enabledelayedexpansion
:waitloop
tasklist /FI "IMAGENAME eq {exe}" | find /I "{exe}" >nul
if %ERRORLEVEL%==0 (
    timeout /t 1 >nul
    goto waitloop
)
copy /Y "{asset}" "{target}" >nul 2>&1
start "" "{target}"
del "{asset}" >nul 2>&1
exit
"#
        )
    } else if lower.ends_with(".exe") {
        format!(
            r#"@echo off
setlocal enabledelayedexpansion
:waitloop
tasklist /FI "IMAGENAME eq {exe}" | find /I "{exe}" >nul
if %ERRORLEVEL%==0 (
    timeout /t 1 >nul
    goto waitloop
)
start /wait "" "{asset}" /S
{launch_installed}
del "{asset}" >nul 2>&1
exit
"#
        )
    } else {
        return Err(format!("Unsupported Windows update asset: {file_name}"));
    };

    let mut file = std::fs::File::create(&script_path)
        .map_err(|e| format!("Failed to create updater script: {e}"))?;
    file.write_all(script_content.as_bytes())
        .map_err(|e| format!("Failed to write updater script: {e}"))?;
    drop(file);

    let mut cmd = std::process::Command::new("cmd.exe");
    cmd.args(["/C", "start", "", &script_path.to_string_lossy()]);
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    cmd.creation_flags(DETACHED_PROCESS);
    cmd.spawn().map_err(|e| {
        log_error!("Failed to launch updater script: {}", e);
        format!("Failed to launch updater script: {e}")
    })?;

    log_info!("Updater script launched. Exiting application to allow update.");
    schedule_exit();
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn write_script(path: &std::path::Path, content: &str) -> Result<(), String> {
    use std::io::Write;
    let mut file =
        std::fs::File::create(path).map_err(|e| format!("Failed to create updater script: {e}"))?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("Failed to write updater script: {e}"))?;
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn spawn_unix_script(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::process::CommandExt;

    let mut cmd = std::process::Command::new("sh");
    cmd.arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);

    cmd.spawn().map_err(|e| {
        log_error!("Failed to launch updater script: {}", e);
        format!("Failed to launch updater script: {e}")
    })?;
    Ok(())
}

#[cfg(target_os = "macos")]
const MACOS_UPDATE_SCRIPT: &str = r#"#!/bin/sh
APP_PID=__PID__
ASSET=__ASSET__
DEST=__DEST__
WAIT=0
while kill -0 "$APP_PID" 2>/dev/null && [ "$WAIT" -lt 120 ]; do
    sleep 1
    WAIT=$((WAIT + 1))
done
if kill -0 "$APP_PID" 2>/dev/null; then exit 1; fi
WORK="$(mktemp -d "${TMPDIR:-/tmp}/clupdate.XXXXXX")" || exit 1
MOUNT=""
SRC=""
case "$ASSET" in
    *.dmg)
        MOUNT="$WORK/mnt"
        mkdir -p "$MOUNT"
        hdiutil attach "$ASSET" -nobrowse -readonly -mountpoint "$MOUNT" >/dev/null 2>&1 || exit 1
        SRC="$(find "$MOUNT" -maxdepth 2 -name '*.app' -type d | head -n 1)"
        ;;
    *.zip)
        ditto -x -k "$ASSET" "$WORK" >/dev/null 2>&1 || exit 1
        SRC="$(find "$WORK" -maxdepth 3 -name '*.app' -type d | head -n 1)"
        ;;
    *)
        exit 1
        ;;
esac
if [ -z "$SRC" ] || [ ! -d "$SRC" ] || [ -z "$DEST" ]; then
    if [ -n "$MOUNT" ]; then hdiutil detach "$MOUNT" >/dev/null 2>&1; fi
    rm -rf "$WORK"
    exit 1
fi
rm -rf "$DEST"
mkdir -p "$(dirname "$DEST")"
cp -R "$SRC" "$DEST" || exit 1
if [ -n "$MOUNT" ]; then hdiutil detach "$MOUNT" >/dev/null 2>&1; fi
rm -rf "$WORK"
rm -f "$ASSET"
xattr -dr com.apple.quarantine "$DEST" >/dev/null 2>&1
open "$DEST"
"#;

#[cfg(target_os = "macos")]
fn current_app_bundle() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe
        .ancestors()
        .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("app"))?;

    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        return None;
    }

    Some(bundle.to_path_buf())
}

#[cfg(target_os = "macos")]
fn install_update(temp_file: &std::path::Path, file_name: &str) -> Result<(), String> {
    let lower = file_name.to_ascii_lowercase();
    if !lower.ends_with(".dmg") && !lower.ends_with(".zip") {
        return Err(format!("Unsupported macOS update asset: {file_name}"));
    }

    let destination = current_app_bundle()
        .unwrap_or_else(|| std::path::PathBuf::from("/Applications/CollapseLoader.app"));
    let script_path = std::env::temp_dir().join("cl_update_and_restart.sh");
    let script = MACOS_UPDATE_SCRIPT
        .replace("__PID__", &std::process::id().to_string())
        .replace("__ASSET__", &shell_quote(&temp_file.to_string_lossy()))
        .replace("__DEST__", &shell_quote(&destination.to_string_lossy()));

    write_script(&script_path, &script)?;
    spawn_unix_script(&script_path)?;

    log_info!("Updater script launched. Exiting application to allow update.");
    schedule_exit();
    Ok(())
}

#[cfg(target_os = "linux")]
const LINUX_UPDATE_SCRIPT: &str = r#"#!/bin/sh
APP_PID=__PID__
ASSET=__ASSET__
TARGET=__TARGET__
EXE=__EXE__
WAIT=0
while kill -0 "$APP_PID" 2>/dev/null && [ "$WAIT" -lt 120 ]; do
    sleep 1
    WAIT=$((WAIT + 1))
done
if kill -0 "$APP_PID" 2>/dev/null; then exit 1; fi
LOWER=$(printf '%s' "$ASSET" | tr '[:upper:]' '[:lower:]')
CLEANUP=1
case "$LOWER" in
    *.appimage)
        if [ -n "$TARGET" ]; then
            if [ -w "$(dirname "$TARGET")" ]; then
                cp -f "$ASSET" "$TARGET"
                chmod +x "$TARGET"
            elif command -v pkexec >/dev/null 2>&1; then
                pkexec install -m 755 "$ASSET" "$TARGET"
            else
                chmod +x "$ASSET"
                TARGET="$ASSET"
            fi
        else
            chmod +x "$ASSET"
            TARGET="$ASSET"
        fi
        ;;
    *.deb)
        if command -v pkexec >/dev/null 2>&1; then
            pkexec dpkg -i "$ASSET"
        elif sudo -n true >/dev/null 2>&1; then
            sudo -n dpkg -i "$ASSET"
        else
            x-terminal-emulator -e "sudo dpkg -i \"$ASSET\"" >/dev/null 2>&1
            CLEANUP=0
        fi
        ;;
    *.rpm)
        if command -v pkexec >/dev/null 2>&1; then
            pkexec rpm -U "$ASSET"
        elif sudo -n true >/dev/null 2>&1; then
            sudo -n rpm -U "$ASSET"
        else
            x-terminal-emulator -e "sudo rpm -U \"$ASSET\"" >/dev/null 2>&1
            CLEANUP=0
        fi
        ;;
    *)
        exit 1
        ;;
esac
if [ "$CLEANUP" = "1" ] && [ "$TARGET" != "$ASSET" ]; then
    rm -f "$ASSET"
fi
if [ -n "$TARGET" ] && [ -x "$TARGET" ]; then
    exec "$TARGET"
fi
if [ -n "$EXE" ] && [ -x "$EXE" ]; then
    exec "$EXE"
fi
"#;

#[cfg(target_os = "linux")]
fn install_update(temp_file: &std::path::Path, file_name: &str) -> Result<(), String> {
    let lower = file_name.to_ascii_lowercase();
    if !lower.ends_with(".appimage") && !lower.ends_with(".deb") && !lower.ends_with(".rpm") {
        return Err(format!("Unsupported Linux update asset: {file_name}"));
    }

    let current_exe = std::env::current_exe()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();

    let appimage_target = if lower.ends_with(".appimage") {
        std::env::var_os("APPIMAGE")
            .map(|path| path.to_string_lossy().to_string())
            .filter(|path| !path.is_empty())
            .or_else(|| {
                if current_exe.to_ascii_lowercase().ends_with(".appimage") {
                    Some(current_exe.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default()
    } else {
        String::new()
    };

    let script_path = std::env::temp_dir().join("cl_update_and_restart.sh");
    let script = LINUX_UPDATE_SCRIPT
        .replace("__PID__", &std::process::id().to_string())
        .replace("__ASSET__", &shell_quote(&temp_file.to_string_lossy()))
        .replace("__TARGET__", &shell_quote(&appimage_target))
        .replace("__EXE__", &shell_quote(&current_exe));

    write_script(&script_path, &script)?;
    spawn_unix_script(&script_path)?;

    log_info!("Updater script launched. Exiting application to allow update.");
    schedule_exit();
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn install_update(_temp_file: &std::path::Path, _file_name: &str) -> Result<(), String> {
    Err("Auto-update not supported on this platform".to_string())
}

#[tauri::command]
pub async fn get_changelog() -> Result<Vec<ChangelogEntry>, String> {
    let release = fetch_latest_release().await?;
    let (changelog, _) = parse_release_changelog(&release.body);
    Ok(changelog)
}

pub(crate) fn extract_changelog_json_block(body: &str) -> Option<String> {
    let marker = if let Some(idx) = body.find("```changelog") {
        Some((idx, "```changelog"))
    } else {
        body.find("``` changelog").map(|idx| (idx, "``` changelog"))
    };

    if let Some((start_idx, _)) = marker {
        let after_marker = &body[start_idx..];
        let first_newline = after_marker.find('\n')?;
        let content_start = start_idx + first_newline + 1;
        let rest = &body[content_start..];
        if let Some(closing_rel) = rest.find("```") {
            let closing_idx = content_start + closing_rel;
            let content = &body[content_start..closing_idx];
            return Some(content.trim().to_string());
        }
    }

    if let Some(details_start) = body.find("<details>") {
        let details_body = &body[details_start..];
        if let Some(json_marker) = details_body.find("```json") {
            let after_marker = &details_body[json_marker..];
            let first_newline = after_marker.find('\n')?;
            let content_start = json_marker + first_newline + 1;
            let rest = &details_body[content_start..];
            if let Some(closing_rel) = rest.find("```") {
                let content = &details_body[content_start..content_start + closing_rel];
                return Some(content.trim().to_string());
            }
        }
    }

    None
}

pub(crate) fn parse_changelog_and_translations(
    content: &str,
) -> Result<(Vec<ChangelogEntry>, Option<JsonValue>), String> {
    if let Ok(v) = serde_json::from_str::<Vec<ChangelogEntry>>(content) {
        return Ok((v, None));
    }

    if let Ok(entry) = serde_json::from_str::<ChangelogEntry>(content) {
        return Ok((vec![entry], None));
    }

    let root: JsonValue = serde_json::from_str(content).map_err(|e| {
        log_warn!(
            "Failed to parse changelog JSON root: {}. Content (truncated): {}",
            e,
            truncate_str(content, 512)
        );
        format!("Failed to parse changelog JSON root: {e}")
    })?;

    if root.is_object() {
        let entries_val = root.get("entries");
        let translations_val = root.get("translations").cloned();

        if let Some(ev) = entries_val {
            let entries_json = serde_json::to_string(ev).map_err(|e| {
                log_warn!(
                    "Failed to serialize entries node: {}. entries node (truncated): {}",
                    e,
                    truncate_str(&ev.to_string(), 512)
                );
                format!("Failed to serialize entries node: {e}")
            })?;
            let entries: Vec<ChangelogEntry> =
                serde_json::from_str(&entries_json).map_err(|e| {
                    log_warn!(
                        "Failed to parse entries array: {}. entries json (truncated): {}",
                        e,
                        truncate_str(&entries_json, 512)
                    );
                    format!("Failed to parse entries array: {e}")
                })?;
            return Ok((entries, translations_val));
        } else {
            log_warn!(
                "Changelog JSON root object does not contain 'entries' key. Root (truncated): {}",
                truncate_str(&root.to_string(), 512)
            );
        }
    } else {
        log_warn!(
            "Changelog JSON root is not an object. Root (truncated): {}",
            truncate_str(&root.to_string(), 512)
        );
    }

    log_warn!(
        "Changelog JSON is not in a recognized format. Content (truncated): {}",
        truncate_str(content, 512)
    );
    Err("Changelog JSON is not in a recognized format".to_string())
}
