use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::models::{TranslationDiffSummary, TranslationEntry, TranslationStatus};

/// Fast structural fingerprint of a game folder.
/// Hashes relative paths, file sizes, and first 4KB of key executable/archive/manifest files
/// so even a 60GB game scans in milliseconds while reliably catching Steam patches.
pub fn compute_game_fingerprint(install_path: &Path) -> std::io::Result<(String, usize)> {
    let mut entries: Vec<(String, u64, String)> = Vec::new();

    for entry in WalkDir::new(install_path)
        .max_depth(5)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let is_key_file = matches!(
            ext.as_str(),
            "exe" | "pak" | "ucas" | "utoc" | "paz" | "locres" | "json" | "ini" | "manifest"
        );
        if !is_key_file {
            continue;
        }

        let rel = path
            .strip_prefix(install_path)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");

        // Skip our own ~mods folder so applying mods does not falsely trigger "game updated"
        if rel.contains("/~mods/") {
            continue;
        }

        let meta = entry.metadata()?;
        let size = meta.len();

        let mut header_buf = [0u8; 4096];
        let mut head_hasher = Sha256::new();
        if let Ok(mut file) = File::open(path) {
            if let Ok(n) = file.read(&mut header_buf) {
                head_hasher.update(&header_buf[..n]);
            }
        }
        let head_hex = hex::encode(head_hasher.finalize());
        entries.push((rel, size, head_hex));
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut total_hasher = Sha256::new();
    for (rel, size, head_hex) in &entries {
        total_hasher.update(rel.as_bytes());
        total_hasher.update(b"|");
        total_hasher.update(size.to_string().as_bytes());
        total_hasher.update(b"|");
        total_hasher.update(head_hex.as_bytes());
        total_hasher.update(b"\n");
    }

    Ok((hex::encode(total_hasher.finalize()), entries.len()))
}

pub fn hash_text(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())
}

/// Incremental diff for Localization mods when a game updates.
/// Preserves existing translations whose source text hash has not changed,
/// flags modified keys as `Changed`, and inserts newly added keys as `New`.
pub fn diff_translations(
    game_id: &str,
    existing: &[TranslationEntry],
    incoming_sources: &[(String, String)],
) -> (Vec<TranslationEntry>, TranslationDiffSummary) {
    let existing_map: HashMap<&str, &TranslationEntry> = existing
        .iter()
        .map(|e| (e.entry_key.as_str(), e))
        .collect();

    let mut result = Vec::with_capacity(incoming_sources.len());
    let mut preserved_count = 0;
    let mut changed_count = 0;
    let mut added_count = 0;

    for (key, new_source) in incoming_sources {
        let new_hash = hash_text(new_source);
        if let Some(old) = existing_map.get(key.as_str()) {
            if old.source_hash == new_hash {
                preserved_count += 1;
                result.push((*old).clone());
            } else {
                changed_count += 1;
                result.push(TranslationEntry {
                    id: old.id.clone(),
                    game_id: game_id.to_string(),
                    entry_key: key.clone(),
                    source_text: new_source.clone(),
                    translated_text: old.translated_text.clone(),
                    source_hash: new_hash,
                    status: TranslationStatus::Changed,
                });
            }
        } else {
            added_count += 1;
            result.push(TranslationEntry {
                id: uuid::Uuid::new_v4().to_string(),
                game_id: game_id.to_string(),
                entry_key: key.clone(),
                source_text: new_source.clone(),
                translated_text: String::new(),
                source_hash: new_hash,
                status: TranslationStatus::New,
            });
        }
    }

    (
        result,
        TranslationDiffSummary {
            preserved_count,
            changed_count,
            added_count,
        },
    )
}
