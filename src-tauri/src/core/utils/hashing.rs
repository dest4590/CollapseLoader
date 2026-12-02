use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const HASH_BUFFER_SIZE: usize = 256 * 1024;

fn calculate_file_hash<D: Digest>(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open file for hashing: {e}"))?;
    let mut reader = BufReader::new(file);
    let mut hasher = D::new();
    let mut buffer = vec![0; HASH_BUFFER_SIZE];

    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|e| format!("Failed to read file: {e}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }

    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>())
}

pub fn calculate_md5_hash(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open file for hashing: {e}"))?;
    let mut reader = BufReader::new(file);
    let mut context = md5::Context::new();
    let mut buffer = vec![0; HASH_BUFFER_SIZE];

    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|e| format!("Failed to read file: {e}"))?;
        if count == 0 {
            break;
        }
        context.consume(&buffer[..count]);
    }

    Ok(format!("{:x}", context.finalize()))
}

pub fn calculate_hash(path: &Path) -> Result<String, String> {
    calculate_file_hash::<Sha256>(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "collapseloader_hash_test_{name}_{}",
            std::process::id()
        ))
    }

    #[test]
    fn md5_matches_known_vector() {
        let path = temp_path("md5_known");
        fs::write(&path, b"abc").expect("test file should be written");

        assert_eq!(
            calculate_md5_hash(&path).expect("md5 should succeed"),
            "900150983cd24fb0d6963f7d28e17f72"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn sha256_matches_known_vector() {
        let path = temp_path("sha256_known");
        fs::write(&path, b"abc").expect("test file should be written");

        assert_eq!(
            calculate_hash(&path).expect("sha256 should succeed"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn hashes_files_larger_than_buffer() {
        let path = temp_path("large");
        let data = vec![0xABu8; HASH_BUFFER_SIZE + 12_345];
        fs::write(&path, &data).expect("test file should be written");

        assert_eq!(
            calculate_md5_hash(&path).expect("md5 should succeed").len(),
            32
        );
        assert_eq!(
            calculate_hash(&path).expect("sha256 should succeed").len(),
            64
        );

        let _ = fs::remove_file(&path);
    }
}
