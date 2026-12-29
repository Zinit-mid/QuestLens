use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use crate::models::GameRecord;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyStatus {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub target_dir: String,
    pub description: String,
    pub auto_installable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallDependencyResult {
    pub dependency_id: String,
    pub installed_path: String,
    pub files_extracted: usize,
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Checks required runtime modding libraries for the selected game (e.g. RE-UE4SS for Remnant FTA).
pub fn check_game_dependencies(game: &GameRecord) -> Vec<DependencyStatus> {
    let install_path = Path::new(&game.install_path);

    match game.adapter_id.as_str() {
        "remnant_fta" => {
            let binaries = install_path.join("Remnant").join("Binaries");
            let win64_dir = if binaries.join("Win64").is_dir() {
                binaries.join("Win64")
            } else if binaries.join("WinGDK").is_dir() {
                binaries.join("WinGDK")
            } else {
                binaries.join("Win64")
            };
            let has_dll = win64_dir.join("dwmapi.dll").is_file()
                || win64_dir.join("xinput1_3.dll").is_file()
                || win64_dir.join("UE4SS.dll").is_file();
            let has_ue4ss_dir = win64_dir.join("ue4ss").is_dir()
                || win64_dir.join("Mods").is_dir();

            let tilde_mods = install_path
                .join("Remnant")
                .join("Content")
                .join("Paks")
                .join("~mods");

            vec![
                DependencyStatus {
                    id: "ue4ss".to_string(),
                    name: "RE-UE4SS Mod Loader (Thư viện chạy Mod Lua)".to_string(),
                    installed: has_dll && has_ue4ss_dir,
                    target_dir: win64_dir.to_string_lossy().to_string(),
                    description: "Bắt buộc để chạy mod tài nguyên (Scrap/Iron/Lumenite), XP và Auto-Loot trong Remnant: From the Ashes.".to_string(),
                    auto_installable: true,
                },
                DependencyStatus {
                    id: "remnant_tilde_mods".to_string(),
                    name: "Thư mục gói mod ~mods".to_string(),
                    installed: tilde_mods.is_dir(),
                    target_dir: tilde_mods.to_string_lossy().to_string(),
                    description: "Thư mục chứa các gói .pak (Việt hóa / DataTable). App tự tạo không cần thao tác tay.".to_string(),
                    auto_installable: true,
                },
            ]
        }
        "crimson_desert" => {
            let bin64 = install_path.join("bin64");
            let has_asi =
                bin64.join("winmm.dll").is_file() || bin64.join("version.dll").is_file();
            vec![DependencyStatus {
                id: "ultimate_asi_loader".to_string(),
                name: "Ultimate ASI Loader (bin64)".to_string(),
                installed: has_asi,
                target_dir: bin64.to_string_lossy().to_string(),
                description: "Cần thiết cho các plugin .asi (minimap, camera, hotkeys) trong Crimson Desert.".to_string(),
                auto_installable: false,
            }]
        }
        _ => Vec::new(),
    }
}

/// Automatically downloads and extracts the latest official RE-UE4SS zip into
/// `<install_path>/Remnant/Binaries/Win64/` — zero manual downloads, zero PowerShell.
pub fn install_remnant_dependency(
    install_path: &Path,
    dependency_id: &str,
) -> Result<InstallDependencyResult, String> {
    if dependency_id == "remnant_tilde_mods" {
        let tilde_mods = install_path
            .join("Remnant")
            .join("Content")
            .join("Paks")
            .join("~mods");
        fs::create_dir_all(&tilde_mods)
            .map_err(|e| format!("Không thể tạo thư mục ~mods: {}", e))?;
        return Ok(InstallDependencyResult {
            dependency_id: dependency_id.to_string(),
            installed_path: tilde_mods.to_string_lossy().to_string(),
            files_extracted: 0,
            message: format!("Đã tạo sẵn thư mục ~mods tại {}", tilde_mods.display()),
        });
    }

    if dependency_id != "ue4ss" {
        return Err(format!("Chưa hỗ trợ tự cài thư viện: {}", dependency_id));
    }

    let win64_dir = install_path
        .join("Remnant")
        .join("Binaries")
        .join("Win64");
    fs::create_dir_all(&win64_dir)
        .map_err(|e| format!("Không thể tạo thư mục Win64: {}", e))?;

    let client = Client::builder()
        .user_agent("ModForge-Studio/0.1.0")
        .build()
        .map_err(|e| format!("Lỗi HTTP client: {}", e))?;

    let release: GithubRelease = client
        .get("https://api.github.com/repos/UE4SS-RE/RE-UE4SS/releases/latest")
        .send()
        .map_err(|e| format!("Không thể kết nối GitHub để tải RE-UE4SS: {}", e))?
        .error_for_status()
        .map_err(|e| format!("GitHub trả về lỗi khi tìm RE-UE4SS: {}", e))?
        .json()
        .map_err(|e| format!("Lỗi phân tích thông tin RE-UE4SS: {}", e))?;

    // Pick the standard release zip (prefer UE4SS_v*.zip, avoid Symbols/zDEV)
    let asset = release
        .assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.starts_with("ue4ss_v")
                && lower.ends_with(".zip")
                && !lower.contains("symbol")
                && !lower.contains("dev")
        })
        .or_else(|| {
            release.assets.iter().find(|a| {
                let lower = a.name.to_ascii_lowercase();
                lower.ends_with(".zip") && !lower.contains("symbol")
            })
        })
        .ok_or_else(|| "Không tìm thấy gói .zip phù hợp trong bản phát hành RE-UE4SS.".to_string())?;

    let zip_bytes = client
        .get(&asset.browser_download_url)
        .send()
        .map_err(|e| format!("Lỗi tải gói {}: {}", asset.name, e))?
        .error_for_status()
        .map_err(|e| format!("Không tải được {}: {}", asset.name, e))?
        .bytes()
        .map_err(|e| format!("Lỗi đọc dữ liệu {}: {}", asset.name, e))?;

    let extracted = extract_zip_bytes(&zip_bytes, &win64_dir)?;

    // Also ensure ue4ss/Mods and ~mods folders exist so mod deployment works immediately
    let _ = fs::create_dir_all(win64_dir.join("ue4ss").join("Mods"));
    let _ = fs::create_dir_all(
        install_path
            .join("Remnant")
            .join("Content")
            .join("Paks")
            .join("~mods"),
    );

    Ok(InstallDependencyResult {
        dependency_id: "ue4ss".to_string(),
        installed_path: win64_dir.to_string_lossy().to_string(),
        files_extracted: extracted,
        message: format!(
            "Đã tự động tải & cài đặt RE-UE4SS ({}) — giải nén {} file vào Win64!",
            release.tag_name, extracted
        ),
    })
}

/// Safely extracts a zip archive from bytes into `dest_dir` (preventing path traversal).
pub fn extract_zip_bytes(zip_bytes: &[u8], dest_dir: &Path) -> Result<usize, String> {
    let reader = Cursor::new(zip_bytes);
    let mut archive =
        ZipArchive::new(reader).map_err(|e| format!("File nén .zip không hợp lệ: {}", e))?;

    let mut count = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Lỗi đọc file trong zip: {}", e))?;

        let enclosed = match entry.enclosed_name() {
            Some(p) => p.to_owned(),
            None => continue,
        };
        let out_path: PathBuf = dest_dir.join(enclosed);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Không tạo được thư mục {}: {}", out_path.display(), e))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Không tạo được thư mục cha: {}", e))?;
            }
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Lỗi giải nén dữ liệu: {}", e))?;
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("Không ghi được file {}: {}", out_path.display(), e))?;
            std::io::Write::write_all(&mut out_file, &buf)
                .map_err(|e| format!("Lỗi ghi đĩa {}: {}", out_path.display(), e))?;
            count += 1;
        }
    }

    Ok(count)
}

/// Reads the tail of `UE4SS.log` (checking both `Win64/UE4SS.log` and `Win64/ue4ss/UE4SS.log`,
/// as well as `WinGDK`) so the user can verify in 1 click whether UE4SS and ModForge_Resources loaded.
pub fn read_ue4ss_log(install_path: &Path) -> Result<String, String> {
    let binaries = install_path.join("Remnant").join("Binaries");
    let candidates = [
        binaries.join("Win64").join("UE4SS.log"),
        binaries.join("Win64").join("ue4ss").join("UE4SS.log"),
        binaries.join("WinGDK").join("UE4SS.log"),
        binaries.join("WinGDK").join("ue4ss").join("UE4SS.log"),
    ];

    for path in &candidates {
        if path.is_file() {
            let content = fs::read_to_string(path)
                .map_err(|e| format!("Không đọc được {}: {}", path.display(), e))?;
            let lines: Vec<&str> = content.lines().collect();
            let start = lines.len().saturating_sub(80);
            return Ok(format!(
                "=== {} (hiển thị {} dòng cuối) ===\n{}",
                path.display(),
                lines.len() - start,
                lines[start..].join("\n")
            ));
        }
    }

    Err("Chưa tìm thấy file UE4SS.log — hãy đảm bảo bạn đã cài RE-UE4SS và mở game Remnant ít nhất 1 lần.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    #[test]
    fn extract_zip_bytes_installs_ue4ss_structure() {
        let mut buf = Vec::new();
        {
            let mut zw = ZipWriter::new(Cursor::new(&mut buf));
            let opts = SimpleFileOptions::default();
            zw.start_file("dwmapi.dll", opts).unwrap();
            zw.write_all(b"fake-dll").unwrap();
            zw.start_file("ue4ss/UE4SS-settings.ini", opts).unwrap();
            zw.write_all(b"[General]\nEnableConsole=0\n").unwrap();
            zw.finish().unwrap();
        }

        let tmp = TempDir::new().unwrap();
        let extracted = extract_zip_bytes(&buf, tmp.path()).unwrap();
        assert_eq!(extracted, 2);
        assert!(tmp.path().join("dwmapi.dll").is_file());
        assert!(tmp.path().join("ue4ss").join("UE4SS-settings.ini").is_file());
    }
}
