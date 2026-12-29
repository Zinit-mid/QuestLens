use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Copies a file or directory recursively to a timestamped backup destination.
pub fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<usize> {
    if !src.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Nguồn sao lưu không tồn tại: {}", src.display()),
        ));
    }

    if src.is_file() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        return Ok(1);
    }

    fs::create_dir_all(dst)?;
    let mut copied = 0usize;

    for entry in WalkDir::new(src).into_iter().filter_map(Result::ok) {
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        let target: PathBuf = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }

    Ok(copied)
}
