//! Global constants and static variables used throughout the application.

use std::{fs, path::PathBuf, sync::LazyLock};

use crate::{core::network::servers::Server, log_debug, log_info};

/// The internal codename for this version of the application.
pub static CODENAME: &str = "Cascade";
/// The current API version string.
pub static API_VERSION: &str = "v1";

pub static GITHUB_REPO_OWNER: &str = "dest4590";
pub static GITHUB_REPO_NAME: &str = "CollapseLoader";
pub static GITHUB_REPO_BRANCH: &str = "dev";

/// Whether the current OS is Linux.
pub static IS_LINUX: bool = cfg!(target_os = "linux");
/// Whether the current OS is macOS.
pub static IS_MACOS: bool = cfg!(target_os = "macos");
/// Whether the current OS is Windows.
pub static IS_WINDOWS: bool = cfg!(target_os = "windows");
/// Whether the current architecture is AArch64 (ARM64).
pub static IS_AARCH64: bool = cfg!(target_arch = "aarch64");

/// Executable file extension for the current platform.
pub static FILE_EXTENSION: &str = if IS_WINDOWS { ".exe" } else { "" };
/// Path separator for environment variables (e.g., CLASSPATH).
pub static PATH_SEPARATOR: &str = if IS_WINDOWS { ";" } else { ":" };

// Platform-specific suffixes for resource files.
pub static LINUX_SUFFIX: &str = "-linux";
pub static MACOS_SUFFIX: &str = "-macos";
pub static ARM64_SUFFIX: &str = "-arm64";
pub static LEGACY_SUFFIX: &str = "-legacy";

/// The directory name for the bundled JDK 21.
pub static JDK21_FOLDER: &str = if IS_LINUX {
    "jdk-21.0.2-linux"
} else if IS_MACOS {
    if IS_AARCH64 {
        "jdk-21.0.9-macos-aarch64"
    } else {
        "jdk-21.0.9-macos-x64"
    }
} else {
    "jdk-21.0.2"
};

/// The directory name for the bundled JDK 25.
pub static JDK25_FOLDER: &str = if IS_LINUX {
    "jdk-25.0.4.1-linux"
} else if IS_MACOS {
    if IS_AARCH64 {
        "jdk-25.0.4.1-macos-aarch64"
    } else {
        "jdk-25.0.4.1-macos-x64"
    }
} else {
    "jdk-25.0.4.1"
};

/// The directory name for the bundled JDK 8.
pub static JDK8_FOLDER: &str = if IS_LINUX {
    "jdk8-linux"
} else if IS_MACOS {
    if IS_AARCH64 {
        "jdk8-macos-aarch64"
    } else {
        "jdk8-macos-x64"
    }
} else {
    "jdk8"
};

/// List of all bundled JDK folder names.
pub static JDK_FOLDERS: LazyLock<Vec<&str>> =
    LazyLock::new(|| vec![JDK25_FOLDER, JDK21_FOLDER, JDK8_FOLDER]);

// Resource folder names.
/// Folder for standard game assets.
pub static ASSETS_FOLDER: &str = "assets";
/// Folder for Fabric-specific assets.
pub static ASSETS_FABRIC_FOLDER: &str = "assets-fabric";
/// Folder for standard game libraries.
pub static LIBRARIES_FOLDER: &str = "libraries";
/// Folder for Fabric-specific libraries.
pub static LIBRARIES_FABRIC_FOLDER: &str = "libraries-fabric";
/// Folder for legacy game libraries.
pub static LIBRARIES_LEGACY_FOLDER: &str = "libraries-legacy";
/// Folder for minimal 1.8.9 vanilla libraries (no Forge).
pub static LIBRARIES_VA1_8_9_FOLDER: &str = "libraries-va1.8.9";
/// Folder for minimal 1.8.9 vanilla libraries with ViaVersion 5.3.0.
pub static LIBRARIES_VA1_8_9_VIA53_FOLDER: &str = "libraries-va1.8.9-via53";
/// Folder for minimal 1.8.9 vanilla libraries with ViaVersion 5.7.1.
pub static LIBRARIES_VA1_8_9_VIA57_FOLDER: &str = "libraries-va1.8.9-via57";
/// Folder for minimal 1.8.9 vanilla libraries with ViaVersion 5.11.0.
pub static LIBRARIES_VA1_8_9_VIA511_FOLDER: &str = "libraries-va1.8.9-via511";
pub static LIBRARIES_121_FOLDER: &str = "libraries-1.21";
/// Folder for standard native libraries.
pub static NATIVES_FOLDER: &str = "natives";
/// Folder for Linux-specific native libraries.
pub static NATIVES_LINUX_FOLDER: &str = "natives-linux";
/// Folder for macOS x64 native libraries.
pub static NATIVES_MACOS_FOLDER: &str = "natives-macos-x64";
/// Folder for macOS ARM64 native libraries.
pub static NATIVES_MACOS_ARM64_FOLDER: &str = "natives-macos-arm64";
/// Folder for legacy native libraries.
pub static NATIVES_LEGACY_FOLDER: &str = "natives-legacy";
/// Folder for legacy Linux native libraries.
pub static NATIVES_LEGACY_LINUX_FOLDER: &str = "natives-legacy-linux";
/// Folders for minimal 1.8.9 vanilla native libraries (per platform).
pub static NATIVES_VA1_8_9_LINUX_FOLDER: &str = "natives-va1.8.9-linux";
pub static NATIVES_VA1_8_9_MACOS_FOLDER: &str = "natives-va1.8.9-macos";
pub static NATIVES_VA1_8_9_WINDOWS_FOLDER: &str = "natives-va1.8.9-windows";
/// Folder for Fabric-specific native libraries.
pub static NATIVES_FABRIC_FOLDER: &str = "natives-fabric";

/// LWJGL 3.3.6 native libraries for 1.16.5.
pub static NATIVES_LWJGL336_WINDOWS_FOLDER: &str = "natives-lwjgl336-windows";
pub static NATIVES_LWJGL336_LINUX_FOLDER: &str = "natives-lwjgl336-linux";
pub static NATIVES_LWJGL336_MACOS_X64_FOLDER: &str = "natives-lwjgl336-macos-x64";
pub static NATIVES_LWJGL336_MACOS_ARM64_FOLDER: &str = "natives-lwjgl336-macos-arm64";

// Resource ZIP file paths relative to the data folder.
/// ZIP file containing standard game assets.
pub static ASSETS_ZIP: &str = "misc/assets.zip";
/// ZIP file containing Fabric-specific assets.
pub static ASSETS_FABRIC_ZIP: &str = "misc/assets-fabric.zip";
/// ZIP file containing standard game libraries.
pub static LIBRARIES_ZIP: &str = "misc/libraries.zip";
/// ZIP file containing Fabric-specific libraries.
pub static LIBRARIES_FABRIC_ZIP: &str = "misc/libraries-fabric.zip";
/// ZIP file containing legacy game libraries.
pub static LIBRARIES_LEGACY_ZIP: &str = "misc/libraries-legacy.zip";
/// ZIP file containing minimal 1.8.9 vanilla libraries (no Forge).
pub static LIBRARIES_VA1_8_9_ZIP: &str = "misc/libraries-va1.8.9.zip";
/// ZIP file containing 1.8.9 libraries with ViaVersion 5.3.0.
pub static LIBRARIES_VA1_8_9_VIA53_ZIP: &str = "misc/libraries-va1.8.9-via53.zip";
/// ZIP file containing 1.8.9 libraries with ViaVersion 5.7.1.
pub static LIBRARIES_VA1_8_9_VIA57_ZIP: &str = "misc/libraries-va1.8.9-via57.zip";
/// ZIP file containing 1.8.9 libraries with ViaVersion 5.11.0.
pub static LIBRARIES_VA1_8_9_VIA511_ZIP: &str = "misc/libraries-va1.8.9-via511.zip";
pub static LIBRARIES_121_ZIP: &str = "misc/libraries-1.21.zip";
/// ZIP file containing standard native libraries.
pub static NATIVES_ZIP: &str = "misc/natives.zip";
/// ZIP file containing Linux-specific native libraries.
pub static NATIVES_LINUX_ZIP: &str = "misc/natives-linux.zip";
/// ZIP file containing macOS x64 native libraries.
pub static NATIVES_MACOS_ZIP: &str = "misc/natives-macos-x64.zip";
/// ZIP file containing macOS ARM64 native libraries.
pub static NATIVES_MACOS_ARM64_ZIP: &str = "misc/natives-macos-arm64.zip";
/// ZIP file containing legacy native libraries.
pub static NATIVES_LEGACY_ZIP: &str = "misc/natives-legacy.zip";
/// ZIP file containing legacy Linux native libraries.
pub static NATIVES_LEGACY_LINUX_ZIP: &str = "misc/natives-legacy-linux.zip";
/// ZIP file containing sub-set legacy native libraries (per platform).
pub static NATIVES_VA1_8_9_LINUX_ZIP: &str = "misc/natives-va1.8.9-linux.zip";
pub static NATIVES_VA1_8_9_MACOS_ZIP: &str = "misc/natives-va1.8.9-macos.zip";
pub static NATIVES_VA1_8_9_WINDOWS_ZIP: &str = "misc/natives-va1.8.9-windows.zip";

/// ZIP files containing LWJGL 3.3.6 native libraries for 1.16.5.
pub static NATIVES_LWJGL336_WINDOWS_ZIP: &str = "misc/natives-lwjgl336-windows.zip";
pub static NATIVES_LWJGL336_LINUX_ZIP: &str = "misc/natives-lwjgl336-linux.zip";
pub static NATIVES_LWJGL336_MACOS_X64_ZIP: &str = "misc/natives-lwjgl336-macos-x64.zip";
pub static NATIVES_LWJGL336_MACOS_ARM64_ZIP: &str = "misc/natives-lwjgl336-macos-arm64.zip";

/// Folder where Minecraft version JARs are stored.
pub static MINECRAFT_VERSIONS_FOLDER: &str = "minecraft-versions";
/// Folder for the Java agent and overlay files.
pub static AGENT_OVERLAY_FOLDER: &str = "agent_overlay";
/// Folder for user-added custom clients.
pub static CUSTOM_CLIENTS_FOLDER: &str = "custom_clients";
/// Folder for client mods.
pub static MODS_FOLDER: &str = "mods";

/// The filename of the Java agent.
pub static AGENT_FILE: &str = "CollapseAgent.jar";
pub static COLLAPSE_PROXY_FILE: &str = "CollapseProxy.jar";
/// The filename of the native overlay library.
pub static OVERLAY_FILE: &str = if IS_LINUX {
    "libCollapseOverlay.so"
} else {
    "CollapseOverlay.dll"
};

/// The IRC server host and port.
pub static IRC_HOST: LazyLock<String> = LazyLock::new(|| {
    if let Ok(url) = std::env::var("FORCE_IRC") {
        if !url.is_empty() {
            log_info!("Using forced IRC server: {}", url);
            return url.to_string();
        }
    }

    "irc.collapseloader.org:1338".to_string()
});

pub static FABRIC_DEPS_URL: &str = "clients/fabric/deps/jars";
pub static FORGE_DEPS_URL: &str = "clients/forge/deps/jars";

pub static VANILLA_CLIENTS_URL: &str = "static/clients.json";
pub static FABRIC_CLIENTS_URL: &str = "static/fabric-clients.json";
pub static FORGE_CLIENTS_URL: &str = "static/forge-clients.json";

fn parse_env_bool(var: &str) -> bool {
    std::env::var(var).ok().is_some_and(|s| {
        let s = s.trim().to_ascii_lowercase();
        matches!(s.as_str(), "1" | "true" | "yes" | "on")
    })
}

pub static SKIP_AGENT_OVERLAY_VERIFICATION: LazyLock<bool> =
    LazyLock::new(|| parse_env_bool("SKIP_AGENT_OVERLAY_VERIFICATION"));

pub static MOCK_CLIENTS: LazyLock<bool> = LazyLock::new(|| parse_env_bool("MOCK_CLIENTS"));

pub static SUPABASE_URL: LazyLock<String> = LazyLock::new(|| {
    std::env::var("SUPABASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://agcviwwsvnozhwpkejpv.supabase.co".to_string())
});

pub static SUPABASE_ANON_KEY: LazyLock<String> = LazyLock::new(|| {
    std::env::var("SUPABASE_ANON_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6ImFnY3Zpd3dzdm5vemh3cGtlanB2Iiwicm9sZSI6ImFub24iLCJpYXQiOjE3NzgxNzQxNjEsImV4cCI6MjA5Mzc1MDE2MX0.AvoEhYrPKQ27WqRqHauYmvShYy8aBk5hOhiQBvIM4GU"
                .to_string()
        })
});

pub static API_SERVERS: LazyLock<Vec<Server>> = LazyLock::new(|| {
    if let Ok(url) = std::env::var("FORCE_API") {
        if !url.is_empty() {
            log_info!("Using forced API server: {}", url);
            return vec![Server::new(&url)];
        }
    }

    vec![Server::new(
        "https://huggingface.co/datasets/Collapsecdn/collapsecdn/resolve/main/",
    )]
});

pub static CDN_SERVERS: LazyLock<Vec<Server>> = LazyLock::new(|| {
    if let Ok(url) = std::env::var("FORCE_CDN") {
        if !url.is_empty() {
            log_info!("Using forced CDN server: {}", url);
            return vec![Server::new(&url)];
        }
    }
    vec![Server::new(
        "https://huggingface.co/datasets/Collapsecdn/collapsecdn/resolve/main/",
    )]
});

pub static ROOT_DIR: LazyLock<String> = LazyLock::new(|| {
    let base_dir = if IS_LINUX {
        std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::var("HOME")
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
                    .unwrap_or_else(|_| PathBuf::from("."))
            })
    } else if IS_MACOS {
        std::env::var("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
            .unwrap_or_else(|_| PathBuf::from("."))
    } else {
        std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                std::env::var("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."))
            })
    };

    let override_file = base_dir.join("CollapseLoaderRoot.txt");
    if let Ok(contents) = fs::read_to_string(&override_file) {
        let override_path = contents.trim_matches(['\n', '\r', '"', '\'']).trim();
        if !override_path.is_empty() {
            let path = PathBuf::from(override_path);
            if path.exists() {
                log_debug!("Using override path: {}", path.display());
                return path.to_string_lossy().to_string();
            }
        }
    }

    if IS_LINUX {
        let legacy_dir = std::env::var("HOME")
            .map(|h| PathBuf::from(h).join("CollapseLoader"))
            .unwrap_or_else(|_| PathBuf::from("CollapseLoader"));

        let xdg_dir = base_dir.join("CollapseLoader");

        if !xdg_dir.exists() && legacy_dir.exists() {
            return legacy_dir.to_string_lossy().to_string();
        }
    }

    let collapse_dir = base_dir.join("CollapseLoader");
    collapse_dir.to_string_lossy().to_string()
});
