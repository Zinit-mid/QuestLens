use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "Zinit-mid/Mod-game";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_notes: String,
    pub release_url: String,
    pub installer_download_url: Option<String>,
    pub installer_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent(format!("ModForge-Studio/{}", APP_VERSION))
        .build()
        .map_err(|e| format!("Không thể khởi tạo HTTP client: {}", e))
}

/// Checks GitHub Releases of `Zinit-mid/Mod-game` for a newer version of ModForge Studio.
pub fn check_app_update() -> Result<AppUpdateInfo, String> {
    let client = http_client()?;
    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        GITHUB_REPO
    );

    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("Không thể kết nối GitHub Releases: {}", e))?;

    if resp.status().as_u16() == 404 {
        return Ok(AppUpdateInfo {
            current_version: APP_VERSION.to_string(),
            latest_version: APP_VERSION.to_string(),
            update_available: false,
            release_notes: "Chưa có bản Release mới nào được xuất bản trên GitHub.".into(),
            release_url: format!("https://github.com/{}/releases", GITHUB_REPO),
            installer_download_url: None,
            installer_name: None,
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub API trả về mã lỗi HTTP {}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .map_err(|e| format!("Lỗi đọc dữ liệu Release từ GitHub: {}", e))?;

    let latest_clean = release.tag_name.trim_start_matches('v').to_string();
    let update_available = is_newer_version(APP_VERSION, &latest_clean);

    // Prefer NSIS `.exe` installer, fallback to `.msi`
    let installer = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
        });

    Ok(AppUpdateInfo {
        current_version: APP_VERSION.to_string(),
        latest_version: latest_clean,
        update_available,
        release_notes: release
            .body
            .unwrap_or_else(|| "Bản cập nhật mới cho ModForge Studio.".into()),
        release_url: release.html_url,
        installer_download_url: installer.map(|a| a.browser_download_url.clone()),
        installer_name: installer.map(|a| a.name.clone()),
    })
}

/// Downloads the Windows installer `.exe`/`.msi` to the system Temp folder and launches it directly
/// (no PowerShell, no manual browser steps).
pub fn download_and_launch_update(
    download_url: &str,
    file_name: &str,
) -> Result<String, String> {
    let client = http_client()?;
    let bytes = client
        .get(download_url)
        .send()
        .map_err(|e| format!("Lỗi tải bản cập nhật: {}", e))?
        .error_for_status()
        .map_err(|e| format!("Link tải bản cập nhật lỗi: {}", e))?
        .bytes()
        .map_err(|e| format!("Lỗi đọc dữ liệu cài đặt: {}", e))?;

    let safe_name: String = file_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();

    let target: PathBuf = std::env::temp_dir().join(&safe_name);
    let mut file =
        File::create(&target).map_err(|e| format!("Không thể tạo file tạm: {}", e))?;
    file.write_all(&bytes)
        .map_err(|e| format!("Không thể ghi file cài đặt: {}", e))?;
    drop(file);

    #[cfg(target_os = "windows")]
    {
        if safe_name.to_ascii_lowercase().ends_with(".msi") {
            Command::new("msiexec")
                .args(["/i", &target.to_string_lossy(), "/passive", "/norestart"])
                .spawn()
                .map_err(|e| format!("Không thể chạy trình cập nhật MSI: {}", e))?;
        } else {
            // NSIS /S performs a silent 1-click update with no Next/Next/Finish wizard steps
            Command::new(&target)
                .arg("/S")
                .spawn()
                .map_err(|e| format!("Không thể chạy trình cập nhật EXE: {}", e))?;
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("true").spawn();
    }

    Ok(format!(
        "Đang tự động cập nhật ({:.1} MB)... App sẽ tự đóng trong giây lát để hoàn tất!",
        bytes.len() as f64 / (1024.0 * 1024.0)
    ))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s
            .trim_start_matches('v')
            .split(|c: char| c == '.' || c == '-')
            .filter_map(|p| p.parse::<u32>().ok());
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_detects_newer_versions() {
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.9", "1.0.0"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.2.1", "0.2.0"));
    }
}
