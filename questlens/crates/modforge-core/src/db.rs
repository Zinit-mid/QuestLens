use std::path::Path;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::models::{
    BackupRecord, EngineKind, GameRecord, LootMarker, LootRarity, ModCategory, ModRecord,
    ModStatus, TranslationEntry, TranslationStatus, UpdateStatus,
};

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Không tìm thấy bản ghi: {0}")]
    NotFound(String),
}

pub type DbResult<T> = Result<T, DbError>;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> DbResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> DbResult<()> {
        self.conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS games (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                adapter_id TEXT NOT NULL,
                engine TEXT NOT NULL,
                install_path TEXT NOT NULL,
                save_path TEXT,
                detected_version TEXT NOT NULL DEFAULT 'unknown',
                last_snapshot_hash TEXT,
                update_status TEXT NOT NULL DEFAULT 'not_scanned',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS mods (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                name TEXT NOT NULL,
                category TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'ready',
                game_version_built_for TEXT NOT NULL DEFAULT 'unknown',
                blueprint_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS translation_entries (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                entry_key TEXT NOT NULL,
                source_text TEXT NOT NULL,
                translated_text TEXT NOT NULL DEFAULT '',
                source_hash TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'new',
                UNIQUE(game_id, entry_key),
                FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS loot_markers (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                zone TEXT NOT NULL,
                title TEXT NOT NULL,
                rarity TEXT NOT NULL,
                x REAL NOT NULL,
                y REAL NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                collected INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS backups (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                backup_type TEXT NOT NULL,
                backup_path TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
            );
            ",
        )?;
        Ok(())
    }

    pub fn insert_game(&self, game: &GameRecord) -> DbResult<()> {
        self.conn.execute(
            "INSERT INTO games (
                id, name, adapter_id, engine, install_path, save_path,
                detected_version, last_snapshot_hash, update_status, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                game.id,
                game.name,
                game.adapter_id,
                engine_to_str(&game.engine),
                game.install_path,
                game.save_path,
                game.detected_version,
                game.last_snapshot_hash,
                update_status_to_str(&game.update_status),
                game.created_at,
                game.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_games(&self) -> DbResult<Vec<GameRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, adapter_id, engine, install_path, save_path,
                    detected_version, last_snapshot_hash, update_status, created_at, updated_at
             FROM games ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(GameRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                adapter_id: row.get(2)?,
                engine: str_to_engine(&row.get::<_, String>(3)?),
                install_path: row.get(4)?,
                save_path: row.get(5)?,
                detected_version: row.get(6)?,
                last_snapshot_hash: row.get(7)?,
                update_status: str_to_update_status(&row.get::<_, String>(8)?),
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn get_game(&self, game_id: &str) -> DbResult<GameRecord> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, adapter_id, engine, install_path, save_path,
                    detected_version, last_snapshot_hash, update_status, created_at, updated_at
             FROM games WHERE id = ?1",
        )?;

        stmt.query_row(params![game_id], |row| {
            Ok(GameRecord {
                id: row.get(0)?,
                name: row.get(1)?,
                adapter_id: row.get(2)?,
                engine: str_to_engine(&row.get::<_, String>(3)?),
                install_path: row.get(4)?,
                save_path: row.get(5)?,
                detected_version: row.get(6)?,
                last_snapshot_hash: row.get(7)?,
                update_status: str_to_update_status(&row.get::<_, String>(8)?),
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })
        .optional()?
        .ok_or_else(|| DbError::NotFound(format!("game {}", game_id)))
    }

    pub fn update_game_snapshot(
        &self,
        game_id: &str,
        fingerprint_hash: &str,
        update_status: &UpdateStatus,
    ) -> DbResult<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE games
             SET last_snapshot_hash = ?1, update_status = ?2, updated_at = ?3
             WHERE id = ?4",
            params![
                fingerprint_hash,
                update_status_to_str(update_status),
                now,
                game_id
            ],
        )?;
        Ok(())
    }

    pub fn insert_mod(&self, m: &ModRecord) -> DbResult<()> {
        self.conn.execute(
            "INSERT INTO mods (
                id, game_id, name, category, description, enabled, status,
                game_version_built_for, blueprint_json, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                m.id,
                m.game_id,
                m.name,
                mod_category_to_str(&m.category),
                m.description,
                if m.enabled { 1 } else { 0 },
                mod_status_to_str(&m.status),
                m.game_version_built_for,
                m.blueprint_json,
                m.created_at,
                m.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_mods_for_game(&self, game_id: &str) -> DbResult<Vec<ModRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, name, category, description, enabled, status,
                    game_version_built_for, blueprint_json, created_at, updated_at
             FROM mods WHERE game_id = ?1 ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map(params![game_id], |row| {
            Ok(ModRecord {
                id: row.get(0)?,
                game_id: row.get(1)?,
                name: row.get(2)?,
                category: str_to_mod_category(&row.get::<_, String>(3)?),
                description: row.get(4)?,
                enabled: row.get::<_, i64>(5)? != 0,
                status: str_to_mod_status(&row.get::<_, String>(6)?),
                game_version_built_for: row.get(7)?,
                blueprint_json: row.get(8)?,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn get_mod(&self, mod_id: &str) -> DbResult<ModRecord> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, name, category, description, enabled, status,
                    game_version_built_for, blueprint_json, created_at, updated_at
             FROM mods WHERE id = ?1",
        )?;

        stmt.query_row(params![mod_id], |row| {
            Ok(ModRecord {
                id: row.get(0)?,
                game_id: row.get(1)?,
                name: row.get(2)?,
                category: str_to_mod_category(&row.get::<_, String>(3)?),
                description: row.get(4)?,
                enabled: row.get::<_, i64>(5)? != 0,
                status: str_to_mod_status(&row.get::<_, String>(6)?),
                game_version_built_for: row.get(7)?,
                blueprint_json: row.get(8)?,
                created_at: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })
        .optional()?
        .ok_or_else(|| DbError::NotFound(format!("mod {}", mod_id)))
    }

    pub fn toggle_mod(&self, mod_id: &str, enabled: bool) -> DbResult<()> {
        let now = Utc::now().to_rfc3339();
        let status = if enabled {
            ModStatus::Applied
        } else {
            ModStatus::Ready
        };
        let affected = self.conn.execute(
            "UPDATE mods SET enabled = ?1, status = ?2, updated_at = ?3 WHERE id = ?4",
            params![
                if enabled { 1 } else { 0 },
                mod_status_to_str(&status),
                now,
                mod_id
            ],
        )?;
        if affected == 0 {
            return Err(DbError::NotFound(format!("mod {}", mod_id)));
        }
        Ok(())
    }

    pub fn mark_game_mods_needs_migration(&self, game_id: &str) -> DbResult<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE mods SET status = 'needs_migration', updated_at = ?1 WHERE game_id = ?2",
            params![now, game_id],
        )?;
        Ok(())
    }

    pub fn mark_mod_migrated(&self, mod_id: &str, new_version: &str, enabled: bool) -> DbResult<()> {
        let now = Utc::now().to_rfc3339();
        let status = if enabled { "applied" } else { "ready" };
        self.conn.execute(
            "UPDATE mods SET status = ?1, game_version_built_for = ?2, updated_at = ?3 WHERE id = ?4",
            params![status, new_version, now, mod_id],
        )?;
        Ok(())
    }

    pub fn delete_mod(&self, mod_id: &str) -> DbResult<()> {
        let affected = self
            .conn
            .execute("DELETE FROM mods WHERE id = ?1", params![mod_id])?;
        if affected == 0 {
            return Err(DbError::NotFound(format!("mod {}", mod_id)));
        }
        Ok(())
    }

    pub fn get_backup(&self, backup_id: &str) -> DbResult<BackupRecord> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, backup_type, backup_path, note, created_at
             FROM backups WHERE id = ?1",
        )?;

        stmt.query_row(params![backup_id], |row| {
            Ok(BackupRecord {
                id: row.get(0)?,
                game_id: row.get(1)?,
                backup_type: row.get(2)?,
                backup_path: row.get(3)?,
                note: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .optional()?
        .ok_or_else(|| DbError::NotFound(format!("backup {}", backup_id)))
    }

    pub fn upsert_translations(&self, entries: &[TranslationEntry]) -> DbResult<()> {
        for e in entries {
            self.conn.execute(
                "INSERT INTO translation_entries (
                    id, game_id, entry_key, source_text, translated_text, source_hash, status
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT(game_id, entry_key) DO UPDATE SET
                    source_text = excluded.source_text,
                    translated_text = excluded.translated_text,
                    source_hash = excluded.source_hash,
                    status = excluded.status",
                params![
                    e.id,
                    e.game_id,
                    e.entry_key,
                    e.source_text,
                    e.translated_text,
                    e.source_hash,
                    translation_status_to_str(&e.status),
                ],
            )?;
        }
        Ok(())
    }

    pub fn list_translations(&self, game_id: &str) -> DbResult<Vec<TranslationEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, entry_key, source_text, translated_text, source_hash, status
             FROM translation_entries WHERE game_id = ?1 ORDER BY entry_key ASC",
        )?;

        let rows = stmt.query_map(params![game_id], |row| {
            Ok(TranslationEntry {
                id: row.get(0)?,
                game_id: row.get(1)?,
                entry_key: row.get(2)?,
                source_text: row.get(3)?,
                translated_text: row.get(4)?,
                source_hash: row.get(5)?,
                status: str_to_translation_status(&row.get::<_, String>(6)?),
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn insert_loot_marker(&self, marker: &LootMarker) -> DbResult<()> {
        self.conn.execute(
            "INSERT INTO loot_markers (id, game_id, zone, title, rarity, x, y, notes, collected)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                marker.id,
                marker.game_id,
                marker.zone,
                marker.title,
                rarity_to_str(&marker.rarity),
                marker.x,
                marker.y,
                marker.notes,
                if marker.collected { 1 } else { 0 },
            ],
        )?;
        Ok(())
    }

    pub fn list_loot_markers(&self, game_id: &str) -> DbResult<Vec<LootMarker>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, zone, title, rarity, x, y, notes, collected
             FROM loot_markers WHERE game_id = ?1 ORDER BY zone ASC, title ASC",
        )?;

        let rows = stmt.query_map(params![game_id], |row| {
            Ok(LootMarker {
                id: row.get(0)?,
                game_id: row.get(1)?,
                zone: row.get(2)?,
                title: row.get(3)?,
                rarity: str_to_rarity(&row.get::<_, String>(4)?),
                x: row.get(5)?,
                y: row.get(6)?,
                notes: row.get(7)?,
                collected: row.get::<_, i64>(8)? != 0,
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    pub fn toggle_loot_collected(&self, marker_id: &str, collected: bool) -> DbResult<()> {
        let affected = self.conn.execute(
            "UPDATE loot_markers SET collected = ?1 WHERE id = ?2",
            params![if collected { 1 } else { 0 }, marker_id],
        )?;
        if affected == 0 {
            return Err(DbError::NotFound(format!("loot_marker {}", marker_id)));
        }
        Ok(())
    }

    pub fn insert_backup(&self, backup: &BackupRecord) -> DbResult<()> {
        self.conn.execute(
            "INSERT INTO backups (id, game_id, backup_type, backup_path, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                backup.id,
                backup.game_id,
                backup.backup_type,
                backup.backup_path,
                backup.note,
                backup.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_backups(&self, game_id: &str) -> DbResult<Vec<BackupRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, game_id, backup_type, backup_path, note, created_at
             FROM backups WHERE game_id = ?1 ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map(params![game_id], |row| {
            Ok(BackupRecord {
                id: row.get(0)?,
                game_id: row.get(1)?,
                backup_type: row.get(2)?,
                backup_path: row.get(3)?,
                note: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }
}

fn engine_to_str(e: &EngineKind) -> &'static str {
    match e {
        EngineKind::UnrealEngine4 => "unreal_engine4",
        EngineKind::UnrealEngine5 => "unreal_engine5",
        EngineKind::BlackSpace => "black_space",
        EngineKind::GenericData => "generic_data",
    }
}

fn str_to_engine(s: &str) -> EngineKind {
    match s {
        "unreal_engine4" => EngineKind::UnrealEngine4,
        "unreal_engine5" => EngineKind::UnrealEngine5,
        "black_space" => EngineKind::BlackSpace,
        _ => EngineKind::GenericData,
    }
}

fn update_status_to_str(s: &UpdateStatus) -> &'static str {
    match s {
        UpdateStatus::NotScanned => "not_scanned",
        UpdateStatus::UpToDate => "up_to_date",
        UpdateStatus::UpdateDetected => "update_detected",
    }
}

fn str_to_update_status(s: &str) -> UpdateStatus {
    match s {
        "up_to_date" => UpdateStatus::UpToDate,
        "update_detected" => UpdateStatus::UpdateDetected,
        _ => UpdateStatus::NotScanned,
    }
}

fn mod_category_to_str(c: &ModCategory) -> &'static str {
    match c {
        ModCategory::Localization => "localization",
        ModCategory::Resource => "resource",
        ModCategory::LootMap => "loot_map",
    }
}

fn str_to_mod_category(s: &str) -> ModCategory {
    match s {
        "localization" => ModCategory::Localization,
        "loot_map" => ModCategory::LootMap,
        _ => ModCategory::Resource,
    }
}

fn mod_status_to_str(s: &ModStatus) -> &'static str {
    match s {
        ModStatus::Ready => "ready",
        ModStatus::Applied => "applied",
        ModStatus::NeedsMigration => "needs_migration",
        ModStatus::Conflict => "conflict",
    }
}

fn str_to_mod_status(s: &str) -> ModStatus {
    match s {
        "applied" => ModStatus::Applied,
        "needs_migration" => ModStatus::NeedsMigration,
        "conflict" => ModStatus::Conflict,
        _ => ModStatus::Ready,
    }
}

fn translation_status_to_str(s: &TranslationStatus) -> &'static str {
    match s {
        TranslationStatus::New => "new",
        TranslationStatus::Translated => "translated",
        TranslationStatus::Changed => "changed",
        TranslationStatus::Reviewed => "reviewed",
    }
}

fn str_to_translation_status(s: &str) -> TranslationStatus {
    match s {
        "translated" => TranslationStatus::Translated,
        "changed" => TranslationStatus::Changed,
        "reviewed" => TranslationStatus::Reviewed,
        _ => TranslationStatus::New,
    }
}

fn rarity_to_str(r: &LootRarity) -> &'static str {
    match r {
        LootRarity::Legendary => "legendary",
        LootRarity::Epic => "epic",
        LootRarity::Rare => "rare",
        LootRarity::Secret => "secret",
    }
}

fn str_to_rarity(s: &str) -> LootRarity {
    match s {
        "legendary" => LootRarity::Legendary,
        "epic" => LootRarity::Epic,
        "secret" => LootRarity::Secret,
        _ => LootRarity::Rare,
    }
}
