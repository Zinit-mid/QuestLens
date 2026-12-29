use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::adapters::detect_adapter;
use crate::models::EngineKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredGame {
    pub name: String,
    pub install_path: String,
    pub save_path: Option<String>,
    pub adapter_id: String,
    pub engine: EngineKind,
    pub source: String,
}

/// Scans the user's PC (Steam libraries across all drives, Epic Games manifests,
/// and common Games folders) to discover installed games automatically.
pub fn scan_installed_games() -> Vec<DiscoveredGame> {
    let mut results = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    // 1. Steam Libraries (parses libraryfolders.vdf + appmanifest_*.acf)
    for steam_lib in collect_steam_library_dirs() {
        scan_steam_library(&steam_lib, &mut results, &mut seen_paths);
    }

    // 2. Epic Games Launcher manifests (*.item JSON)
    let epic_manifests = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if epic_manifests.is_dir() {
        scan_epic_manifests(&epic_manifests, &mut results, &mut seen_paths);
    }

    // 3. Common Games / GOG / Xbox folders across all existing Windows drives
    for root in collect_common_game_roots() {
        scan_generic_game_root(&root, &mut results, &mut seen_paths);
    }

    // Sort: prioritized games (Remnant / Crimson Desert) first, then alphabetically
    results.sort_by(|a, b| {
        let prio = |id: &str| match id {
            "remnant_fta" => 0,
            "crimson_desert" => 1,
            _ => 2,
        };
        prio(&a.adapter_id)
            .cmp(&prio(&b.adapter_id))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    results
}

fn normalize_key(p: &Path) -> String {
    p.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn register_discovered(
    name: String,
    install_path: PathBuf,
    source: &str,
    results: &mut Vec<DiscoveredGame>,
    seen_paths: &mut HashSet<String>,
) {
    if !install_path.is_dir() {
        return;
    }
    let key = normalize_key(&install_path);
    if !seen_paths.insert(key) {
        return;
    }

    let detection = detect_adapter(&install_path, None);
    results.push(DiscoveredGame {
        name,
        install_path: install_path.to_string_lossy().to_string(),
        save_path: detection.suggested_save_path,
        adapter_id: detection.adapter_id,
        engine: detection.engine,
        source: source.to_string(),
    });
}

fn collect_steam_library_dirs() -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let mut seen = HashSet::new();

    let mut add_lib = |p: PathBuf| {
        let steamapps = if p.file_name().and_then(|n| n.to_str()) == Some("steamapps") {
            p
        } else {
            p.join("steamapps")
        };
        if steamapps.is_dir() {
            let k = normalize_key(&steamapps);
            if seen.insert(k) {
                libs.push(steamapps);
            }
        }
    };

    // Standard Steam locations + libraryfolders.vdf parsing
    let default_steams = [
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
    ];

    for steam_root in &default_steams {
        let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
        if vdf.is_file() {
            if let Ok(content) = fs::read_to_string(&vdf) {
                for parsed in parse_steam_vdf_paths(&content) {
                    add_lib(PathBuf::from(parsed));
                }
            }
        }
        add_lib(steam_root.clone());
    }

    // Also probe drive letters C..Z for SteamLibrary / Steam folders
    for drive in b'C'..=b'Z' {
        let d = drive as char;
        for sub in ["SteamLibrary", "Steam", r"Games\SteamLibrary", r"Program Files (x86)\Steam"] {
            let candidate = PathBuf::from(format!(r"{}:\{}", d, sub));
            if candidate.is_dir() {
                add_lib(candidate);
            }
        }
    }

    libs
}

/// Extracts `"path" "..."` entries from Steam's `libraryfolders.vdf`.
pub fn parse_steam_vdf_paths(vdf_content: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in vdf_content.lines() {
        let tokens: Vec<&str> = line
            .split('"')
            .enumerate()
            .filter_map(|(idx, part)| if idx % 2 == 1 { Some(part) } else { None })
            .collect();
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("path") {
            out.push(tokens[1].replace("\\\\", "\\"));
        }
    }
    out
}

/// Parses `appmanifest_*.acf` inside a `steamapps/` folder.
pub fn scan_steam_library(
    steamapps_dir: &Path,
    results: &mut Vec<DiscoveredGame>,
    seen_paths: &mut HashSet<String>,
) {
    let entries = match fs::read_dir(steamapps_dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    let common_dir = steamapps_dir.join("common");

    for entry in entries.flatten() {
        let path = entry.path();
        let fname = match path.file_name().and_then(|s| s.to_str()) {
            Some(n) => n,
            None => continue,
        };
        if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&path) {
            if let Some((name, installdir)) = parse_acf_manifest(&content) {
                let lower = name.to_ascii_lowercase();
                if lower.contains("redistributable")
                    || lower.starts_with("proton ")
                    || lower.contains("steam linux runtime")
                {
                    continue;
                }
                let game_path = common_dir.join(installdir);
                register_discovered(name, game_path, "Steam", results, seen_paths);
            }
        }
    }
}

pub fn parse_acf_manifest(content: &str) -> Option<(String, String)> {
    let mut name: Option<String> = None;
    let mut installdir: Option<String> = None;

    for line in content.lines() {
        let tokens: Vec<&str> = line
            .split('"')
            .enumerate()
            .filter_map(|(idx, part)| if idx % 2 == 1 { Some(part) } else { None })
            .collect();
        if tokens.len() >= 2 {
            if tokens[0].eq_ignore_ascii_case("name") {
                name = Some(tokens[1].to_string());
            } else if tokens[0].eq_ignore_ascii_case("installdir") {
                installdir = Some(tokens[1].to_string());
            }
        }
    }

    match (name, installdir) {
        (Some(n), Some(dir)) => Some((n, dir)),
        _ => None,
    }
}

fn scan_epic_manifests(
    manifests_dir: &Path,
    results: &mut Vec<DiscoveredGame>,
    seen_paths: &mut HashSet<String>,
) {
    let entries = match fs::read_dir(manifests_dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                let name = val.get("DisplayName").and_then(|v| v.as_str());
                let loc = val.get("InstallLocation").and_then(|v| v.as_str());
                if let (Some(n), Some(l)) = (name, loc) {
                    register_discovered(
                        n.to_string(),
                        PathBuf::from(l),
                        "Epic Games",
                        results,
                        seen_paths,
                    );
                }
            }
        }
    }
}

fn collect_common_game_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for drive in b'C'..=b'Z' {
        let d = drive as char;
        for sub in [
            "Games",
            "Game",
            "PC Games",
            "XboxGames",
            "GOG Games",
            "Epic Games",
            r"Program Files\Epic Games",
            r"Program Files (x86)\GOG Galaxy\Games",
        ] {
            let p = PathBuf::from(format!(r"{}:\{}", d, sub));
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    roots
}

fn scan_generic_game_root(
    root: &Path,
    results: &mut Vec<DiscoveredGame>,
    seen_paths: &mut HashSet<String>,
) {
    let entries = match fs::read_dir(root) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) if !n.starts_with('.') => n.to_string(),
            _ => continue,
        };
        if looks_like_game_folder(&path) {
            register_discovered(name, path, "Local PC", results, seen_paths);
        }
    }
}

fn looks_like_game_folder(dir: &Path) -> bool {
    if dir.join("Remnant").join("Content").join("Paks").is_dir()
        || (dir.join("bin64").is_dir() && dir.join("0000").is_dir())
    {
        return true;
    }

    for entry in WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() {
            if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("exe") {
                    return true;
                }
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn parses_steam_vdf_and_acf_manifests_correctly() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "C:\\Program Files (x86)\\Steam"
    }
    "1"
    {
        "path"      "D:\\SteamLibrary"
    }
}
"#;
        let paths = parse_steam_vdf_paths(vdf);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[1], r"D:\SteamLibrary");

        let tmp = TempDir::new().unwrap();
        let steamapps = tmp.path().join("steamapps");
        let remnant_dir = steamapps.join("common").join("Remnant");
        fs::create_dir_all(remnant_dir.join("Remnant").join("Content").join("Paks")).unwrap();

        let acf = r#"
"AppState"
{
    "appid"     "617290"
    "name"      "Remnant: From the Ashes"
    "installdir"    "Remnant"
}
"#;
        fs::write(steamapps.join("appmanifest_617290.acf"), acf).unwrap();

        let mut results = Vec::new();
        let mut seen = HashSet::new();
        scan_steam_library(&steamapps, &mut results, &mut seen);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "Remnant: From the Ashes");
        assert_eq!(results[0].adapter_id, "remnant_fta");
        assert_eq!(results[0].engine, EngineKind::UnrealEngine4);
        assert_eq!(results[0].source, "Steam");
    }
}
