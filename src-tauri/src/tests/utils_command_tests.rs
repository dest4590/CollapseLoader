use crate::commands::utils::{compute_storage_usage, decode_base64, encode_base64, get_version};
use std::fs;
use std::path::{Path, PathBuf};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "collapseloader_utils_test_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn encode_and_decode_base64_round_trip() {
    let encoded = encode_base64("CollapseLoader".to_string())
        .await
        .expect("encode should succeed");
    let decoded = decode_base64(encoded).await.expect("decode should succeed");

    assert_eq!(decoded, "CollapseLoader");
}

#[tokio::test]
async fn decode_base64_rejects_invalid_payload() {
    let error = decode_base64("not-base64!!!".to_string())
        .await
        .expect_err("invalid payload should fail");

    assert_eq!(error, "Failed to decode base64");
}

#[tokio::test]
async fn decode_base64_rejects_invalid_utf8() {
    let error = decode_base64("//4=".to_string())
        .await
        .expect_err("invalid UTF-8 should fail");

    assert_eq!(error, "Failed to decode base64 to UTF-8 string");
}

#[test]
fn get_version_returns_expected_metadata_keys() {
    let version = get_version().expect("version command should succeed");

    assert!(version.get("version").is_some());
    assert!(version.get("codename").is_some());
    assert!(version.get("commitHash").is_some());
    assert!(version.get("commitMessage").is_some());
    assert!(version.get("branch").is_some());
    assert!(version.get("development").is_some());
}

fn write_sized_file(path: &Path, size: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent dir should be created");
    }
    fs::write(path, vec![0u8; size]).expect("test file should be written");
}

#[test]
fn compute_storage_usage_classifies_directories_in_one_pass() {
    let temp_dir = TempDir::new("storage_usage");
    let root = temp_dir.path();

    write_sized_file(&root.join("config.json"), 3);
    write_sized_file(&root.join("libraries").join("nested").join("a.jar"), 5);
    write_sized_file(&root.join("libraries-fabric").join("b.jar"), 6);
    write_sized_file(&root.join("natives").join("n.txt"), 2);
    write_sized_file(&root.join("assets").join("c.txt"), 4);
    write_sized_file(&root.join("minecraft-versions").join("mc.txt"), 7);
    write_sized_file(&root.join("custom_clients").join("cc.txt"), 8);
    write_sized_file(&root.join("jdk21").join("java.txt"), 9);
    write_sized_file(&root.join("myclient").join("client.txt"), 10);
    write_sized_file(&root.join("cache").join("cached.bin"), 11);

    let usage = compute_storage_usage(root);

    assert_eq!(usage.libraries, 11);
    assert_eq!(usage.natives, 2);
    assert_eq!(usage.assets, 4);
    assert_eq!(usage.clients, 25);
    assert_eq!(usage.java, 9);
    assert_eq!(usage.total, 65);
    assert_eq!(usage.other, 14);
}

#[test]
fn compute_storage_usage_returns_zeros_for_missing_root() {
    let temp_dir = TempDir::new("storage_usage_missing");

    let usage = compute_storage_usage(&temp_dir.path().join("missing"));

    assert_eq!(usage.total, 0);
    assert_eq!(usage.clients, 0);
    assert_eq!(usage.libraries, 0);
    assert_eq!(usage.natives, 0);
    assert_eq!(usage.assets, 0);
    assert_eq!(usage.java, 0);
    assert_eq!(usage.other, 0);
}
