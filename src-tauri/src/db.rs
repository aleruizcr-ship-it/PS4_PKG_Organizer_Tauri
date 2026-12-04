use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::models::{AppSettings, ErrorLogRecord, PackageRecord, RenameHistoryRecord};

pub struct Database {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub covers_dir: PathBuf,
}

fn utc_now() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Database {
    pub fn open_default() -> Result<Self, String> {
        let base = directories::ProjectDirs::from("com", "ps4pkgorganizer", "PS4_PKG_Organizer")
            .map(|d| d.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("data"));
        let data_dir = base.join("data");
        let covers_dir = data_dir.join("covers");
        std::fs::create_dir_all(&covers_dir).map_err(|e| e.to_string())?;
        Self::open_at(&data_dir.join("ps4_pkg_organizer_v2.db"), data_dir, covers_dir)
    }

    pub fn open_at(db_path: &Path, data_dir: PathBuf, covers_dir: PathBuf) -> Result<Self, String> {
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        let db = Self {
            conn: Mutex::new(conn),
            data_dir,
            covers_dir,
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                folder_path TEXT NOT NULL,
                original_filename TEXT NOT NULL,
                current_filename TEXT NOT NULL,
                file_size INTEGER DEFAULT 0,
                file_mtime INTEGER DEFAULT 0,
                file_hash TEXT DEFAULT '',
                quick_hash TEXT DEFAULT '',
                title_id TEXT DEFAULT '',
                content_id TEXT DEFAULT '',
                game_title TEXT DEFAULT '',
                commercial_name TEXT DEFAULT '',
                category TEXT DEFAULT 'DESCONOCIDO',
                sub_label TEXT DEFAULT '',
                version TEXT DEFAULT '',
                min_firmware TEXT DEFAULT '',
                region TEXT DEFAULT '',
                developer TEXT DEFAULT '',
                associated_game TEXT DEFAULT '',
                associated_title_id TEXT DEFAULT '',
                identification_status TEXT DEFAULT 'PENDING',
                confidence_level TEXT DEFAULT 'NINGUNA',
                confidence_score INTEGER DEFAULT 0,
                confidence_reason TEXT DEFAULT '',
                error_message TEXT DEFAULT '',
                notes TEXT DEFAULT '',
                cover_path TEXT DEFAULT '',
                is_manual INTEGER DEFAULT 0,
                is_missing INTEGER DEFAULT 0,
                raw_metadata_json TEXT DEFAULT '{}',
                last_analyzed TEXT DEFAULT '',
                UNIQUE(folder_path, current_filename)
            );
            CREATE INDEX IF NOT EXISTS idx_pkg_folder ON packages(folder_path);
            CREATE INDEX IF NOT EXISTS idx_pkg_tid ON packages(title_id);
            CREATE TABLE IF NOT EXISTS rename_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_id INTEGER,
                folder_path TEXT NOT NULL,
                old_filename TEXT NOT NULL,
                new_filename TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                reverted INTEGER DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS online_cache (
                cache_key TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                response_json TEXT NOT NULL,
                timestamp TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS error_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                level TEXT NOT NULL,
                filename TEXT DEFAULT '',
                message TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())
    }

    pub fn get_settings(&self) -> AppSettings {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        raw.and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn row_to_pkg(row: &Row) -> rusqlite::Result<PackageRecord> {
        Ok(PackageRecord {
            id: Some(row.get(0)?),
            folder_path: row.get(1)?,
            original_filename: row.get(2)?,
            current_filename: row.get(3)?,
            file_size: row.get::<_, i64>(4)? as u64,
            file_mtime: row.get(5)?,
            file_hash: row.get(6)?,
            quick_hash: row.get(7)?,
            title_id: row.get(8)?,
            content_id: row.get(9)?,
            game_title: row.get(10)?,
            commercial_name: row.get(11)?,
            category: row.get(12)?,
            sub_label: row.get(13)?,
            version: row.get(14)?,
            min_firmware: row.get(15)?,
            region: row.get(16)?,
            developer: row.get(17)?,
            associated_game: row.get(18)?,
            associated_title_id: row.get(19)?,
            identification_status: row.get(20)?,
            confidence_level: row.get(21)?,
            confidence_score: row.get(22)?,
            confidence_reason: row.get(23)?,
            error_message: row.get(24)?,
            notes: row.get(25)?,
            cover_path: row.get(26)?,
            is_manual: row.get::<_, i64>(27)? != 0,
            is_missing: row.get::<_, i64>(28)? != 0,
            raw_metadata_json: row.get(29)?,
            last_analyzed: row.get(30)?,
        })
    }

    pub fn upsert_package(&self, pkg: &mut PackageRecord) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        if pkg.last_analyzed.is_empty() {
            pkg.last_analyzed = utc_now();
        }
        if let Some(id) = pkg.id {
            conn.execute(
                "UPDATE packages SET
                    folder_path=?1, original_filename=?2, current_filename=?3, file_size=?4,
                    file_mtime=?5, file_hash=?6, quick_hash=?7, title_id=?8, content_id=?9,
                    game_title=?10, commercial_name=?11, category=?12, sub_label=?13, version=?14,
                    min_firmware=?15, region=?16, developer=?17, associated_game=?18,
                    associated_title_id=?19, identification_status=?20, confidence_level=?21,
                    confidence_score=?22, confidence_reason=?23, error_message=?24, notes=?25,
                    cover_path=?26, is_manual=?27, is_missing=?28, raw_metadata_json=?29,
                    last_analyzed=?30
                 WHERE id=?31",
                params![
                    pkg.folder_path, pkg.original_filename, pkg.current_filename,
                    pkg.file_size as i64, pkg.file_mtime, pkg.file_hash, pkg.quick_hash,
                    pkg.title_id, pkg.content_id, pkg.game_title, pkg.commercial_name,
                    pkg.category, pkg.sub_label, pkg.version, pkg.min_firmware, pkg.region,
                    pkg.developer, pkg.associated_game, pkg.associated_title_id,
                    pkg.identification_status, pkg.confidence_level, pkg.confidence_score,
                    pkg.confidence_reason, pkg.error_message, pkg.notes, pkg.cover_path,
                    pkg.is_manual as i64, pkg.is_missing as i64, pkg.raw_metadata_json,
                    pkg.last_analyzed, id
                ],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "INSERT INTO packages (
                    folder_path, original_filename, current_filename, file_size, file_mtime,
                    file_hash, quick_hash, title_id, content_id, game_title, commercial_name,
                    category, sub_label, version, min_firmware, region, developer, associated_game,
                    associated_title_id, identification_status, confidence_level, confidence_score,
                    confidence_reason, error_message, notes, cover_path, is_manual, is_missing,
                    raw_metadata_json, last_analyzed
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30
                 )
                 ON CONFLICT(folder_path, current_filename) DO UPDATE SET
                    file_size=excluded.file_size, file_mtime=excluded.file_mtime,
                    file_hash=excluded.file_hash, quick_hash=excluded.quick_hash,
                    title_id=excluded.title_id, content_id=excluded.content_id,
                    game_title=excluded.game_title, commercial_name=excluded.commercial_name,
                    category=excluded.category, sub_label=excluded.sub_label,
                    version=excluded.version, min_firmware=excluded.min_firmware,
                    region=excluded.region, developer=excluded.developer,
                    associated_game=excluded.associated_game,
                    associated_title_id=excluded.associated_title_id,
                    identification_status=excluded.identification_status,
                    confidence_level=excluded.confidence_level,
                    confidence_score=excluded.confidence_score,
                    confidence_reason=excluded.confidence_reason,
                    error_message=excluded.error_message, notes=excluded.notes,
                    cover_path=excluded.cover_path, is_manual=excluded.is_manual,
                    is_missing=excluded.is_missing, raw_metadata_json=excluded.raw_metadata_json,
                    last_analyzed=excluded.last_analyzed",
                params![
                    pkg.folder_path, pkg.original_filename, pkg.current_filename,
                    pkg.file_size as i64, pkg.file_mtime, pkg.file_hash, pkg.quick_hash,
                    pkg.title_id, pkg.content_id, pkg.game_title, pkg.commercial_name,
                    pkg.category, pkg.sub_label, pkg.version, pkg.min_firmware, pkg.region,
                    pkg.developer, pkg.associated_game, pkg.associated_title_id,
                    pkg.identification_status, pkg.confidence_level, pkg.confidence_score,
                    pkg.confidence_reason, pkg.error_message, pkg.notes, pkg.cover_path,
                    pkg.is_manual as i64, pkg.is_missing as i64, pkg.raw_metadata_json,
                    pkg.last_analyzed
                ],
            )
            .map_err(|e| e.to_string())?;

            let id: i64 = conn
                .query_row(
                    "SELECT id FROM packages WHERE folder_path=?1 AND current_filename=?2",
                    params![pkg.folder_path, pkg.current_filename],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            pkg.id = Some(id);
        }
        Ok(())
    }

    pub fn get_package_by_id(&self, id: i64) -> Result<Option<PackageRecord>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row("SELECT * FROM packages WHERE id=?1", params![id], Self::row_to_pkg)
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn get_package_by_path(&self, folder: &str, filename: &str) -> Result<Option<PackageRecord>, String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT * FROM packages WHERE folder_path=?1 AND current_filename=?2",
            params![folder, filename],
            Self::row_to_pkg,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    pub fn get_packages_in_folder(&self, folder: &str, recursive: bool) -> Result<Vec<PackageRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let mut list = Vec::new();
        if recursive {
            let mut stmt = conn
                .prepare("SELECT * FROM packages WHERE is_missing = 0 ORDER BY current_filename COLLATE NOCASE")
                .map_err(|e| e.to_string())?;
            let prefix = folder.to_lowercase();
            let rows = stmt
                .query_map([], Self::row_to_pkg)
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                if r.folder_path.to_lowercase().starts_with(&prefix) {
                    list.push(r);
                }
            }
        } else {
            let mut stmt = conn
                .prepare("SELECT * FROM packages WHERE folder_path=?1 AND is_missing = 0 ORDER BY current_filename COLLATE NOCASE")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![folder], Self::row_to_pkg)
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                list.push(r);
            }
        }
        Ok(list)
    }

    pub fn mark_missing_except(&self, folder: &str, existing: &HashSet<String>) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, current_filename FROM packages WHERE folder_path=?1")
            .map_err(|e| e.to_string())?;
        let pairs: Vec<(i64, String)> = stmt
            .query_map(params![folder], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        for (id, fname) in pairs {
            if !existing.contains(&fname) {
                let _ = conn.execute("UPDATE packages SET is_missing = 1 WHERE id=?1", params![id]);
            }
        }
        Ok(())
    }

    pub fn update_package_filename(&self, id: i64, new_name: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE packages SET current_filename=?1 WHERE id=?2",
            params![new_name, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_rename_history(
        &self,
        package_id: Option<i64>,
        folder_path: &str,
        old_filename: &str,
        new_filename: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO rename_history (package_id, folder_path, old_filename, new_filename, timestamp, reverted)
             VALUES (?1, ?2, ?3, ?4, ?5, 0)",
            params![package_id, folder_path, old_filename, new_filename, utc_now()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_rename_history(&self, folder: Option<&str>) -> Result<Vec<RenameHistoryRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        if let Some(f) = folder {
            let mut stmt = conn
                .prepare("SELECT id, package_id, folder_path, old_filename, new_filename, timestamp, reverted FROM rename_history WHERE folder_path=?1 ORDER BY id DESC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![f], |r| {
                    Ok(RenameHistoryRecord {
                        id: r.get(0)?,
                        package_id: r.get(1)?,
                        folder_path: r.get(2)?,
                        old_filename: r.get(3)?,
                        new_filename: r.get(4)?,
                        timestamp: r.get(5)?,
                        reverted: r.get::<_, i64>(6)? != 0,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                out.push(r);
            }
        } else {
            let mut stmt = conn
                .prepare("SELECT id, package_id, folder_path, old_filename, new_filename, timestamp, reverted FROM rename_history ORDER BY id DESC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(RenameHistoryRecord {
                        id: r.get(0)?,
                        package_id: r.get(1)?,
                        folder_path: r.get(2)?,
                        old_filename: r.get(3)?,
                        new_filename: r.get(4)?,
                        timestamp: r.get(5)?,
                        reverted: r.get::<_, i64>(6)? != 0,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                out.push(r);
            }
        }
        Ok(out)
    }

    pub fn mark_history_reverted(&self, history_id: i64) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE rename_history SET reverted = 1 WHERE id=?1",
            params![history_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_online_cache(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT response_json FROM online_cache WHERE cache_key=?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn set_online_cache(&self, key: &str, source: &str, json: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO online_cache (cache_key, source, response_json, timestamp)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(cache_key) DO UPDATE SET source=excluded.source, response_json=excluded.response_json, timestamp=excluded.timestamp",
            params![key, source, json, utc_now()],
        );
    }

    pub fn log_error(&self, message: &str, filename: &str, level: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO error_log (timestamp, level, filename, message) VALUES (?1, ?2, ?3, ?4)",
            params![utc_now(), level, filename, message],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_error_logs(&self) -> Result<Vec<ErrorLogRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, timestamp, level, filename, message FROM error_log ORDER BY id DESC LIMIT 200")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ErrorLogRecord {
                    id: r.get(0)?,
                    timestamp: r.get(1)?,
                    level: r.get(2)?,
                    filename: r.get(3)?,
                    message: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.flatten().collect())
    }

    pub fn clear_error_logs(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM error_log", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
