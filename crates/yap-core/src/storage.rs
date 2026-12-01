use crate::app_detector::{AppMapping, ContextFamily};
use crate::config::app_data_dir;
use crate::error::AppError;
use crate::events::VoiceMode;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use yap_scenes::heatmap::DailyActivity;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: String,
    pub context_label: String,
    pub context_family: ContextFamily,
    pub provider_kind: String,
    pub raw_text: String,
    pub polished_text: String,
    pub language: Option<String>,
    pub duration_ms: i64,
    pub mode: VoiceMode,
    pub answer_text: Option<String>,
    pub output_status: String,
    pub output_error: Option<String>,
    pub has_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CorrectionRule {
    pub id: i64,
    pub pattern: String,
    pub replacement: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatsSnapshot {
    pub total_sessions: u64,
    pub total_words: u64,
    pub total_duration_ms: u64,
    pub streak_days: u64,
    pub daily_activity: Vec<DailyActivity>,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open_default() -> Result<Self, AppError> {
        let path = app_data_dir()?.join("yap.db");
        Self::open_path(&path)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_path(path: &Path) -> Result<Self, AppError> {
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at TEXT NOT NULL,
                context_label TEXT NOT NULL DEFAULT 'General',
                context_family TEXT NOT NULL DEFAULT 'general',
                provider_kind TEXT NOT NULL DEFAULT '',
                raw_text TEXT NOT NULL,
                polished_text TEXT NOT NULL,
                language TEXT,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                mode TEXT NOT NULL DEFAULT 'dictation',
                answer_text TEXT,
                output_status TEXT NOT NULL DEFAULT 'ok',
                output_error TEXT
            );
            CREATE TABLE IF NOT EXISTS history_audio (
                history_id INTEGER PRIMARY KEY REFERENCES history(id) ON DELETE CASCADE,
                wav_bytes BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS dictionary (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                word TEXT NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS correction_rules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                pattern TEXT NOT NULL,
                replacement TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE IF NOT EXISTS app_mappings (
                app_identifier TEXT PRIMARY KEY,
                display_name TEXT NOT NULL,
                family TEXT NOT NULL,
                custom_scene_id TEXT
            );",
        )?;
        Ok(())
    }

    #[expect(clippy::too_many_arguments, reason = "Direct SQLite row insertion")]
    pub fn insert_history(
        &self,
        context_label: &str,
        context_family: ContextFamily,
        provider_kind: &str,
        raw_text: &str,
        polished_text: &str,
        language: Option<&str>,
        duration_ms: i64,
        mode: VoiceMode,
        answer_text: Option<&str>,
        output_status: &str,
        output_error: Option<&str>,
        wav_audio: Option<&[u8]>,
    ) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let now = chrono::Utc::now().to_rfc3339();
        let mode_str = match mode {
            VoiceMode::Dictation => "dictation",
            VoiceMode::Ask => "ask",
            VoiceMode::Translate => "translate",
        };
        conn.execute(
            "INSERT INTO history (
                created_at, context_label, context_family, provider_kind,
                raw_text, polished_text, language, duration_ms, mode,
                answer_text, output_status, output_error
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                now,
                context_label,
                context_family.as_str(),
                provider_kind,
                raw_text,
                polished_text,
                language,
                duration_ms,
                mode_str,
                answer_text,
                output_status,
                output_error,
            ],
        )?;
        let id = conn.last_insert_rowid();
        if let Some(bytes) = wav_audio {
            conn.execute(
                "INSERT OR REPLACE INTO history_audio (history_id, wav_bytes) VALUES (?1, ?2)",
                params![id, bytes],
            )?;
        }
        Ok(id)
    }

    pub fn list_history(
        &self,
        query: &str,
        mode_filter: Option<VoiceMode>,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let mut sql = String::from(
            "SELECT h.id, h.created_at, h.context_label, h.context_family, h.provider_kind,
                    h.raw_text, h.polished_text, h.language, h.duration_ms, h.mode,
                    h.answer_text, h.output_status, h.output_error,
                    EXISTS(SELECT 1 FROM history_audio a WHERE a.history_id = h.id)
             FROM history h WHERE 1=1",
        );
        let mut bind_vals: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(m) = mode_filter {
            let m_str = match m {
                VoiceMode::Dictation => "dictation",
                VoiceMode::Ask => "ask",
                VoiceMode::Translate => "translate",
            };
            sql.push_str(" AND h.mode = ?");
            bind_vals.push(Box::new(m_str.to_string()));
        }
        let q = query.trim();
        if !q.is_empty() {
            sql.push_str(" AND (h.raw_text LIKE ? OR h.polished_text LIKE ? OR COALESCE(h.answer_text, '') LIKE ?)");
            let pat = format!("%{q}%");
            bind_vals.push(Box::new(pat.clone()));
            bind_vals.push(Box::new(pat.clone()));
            bind_vals.push(Box::new(pat));
        }
        sql.push_str(" ORDER BY h.id DESC LIMIT ?");
        bind_vals.push(Box::new(limit as i64));

        let params_refs: Vec<&dyn rusqlite::ToSql> = bind_vals.iter().map(|b| b.as_ref()).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_refs.as_slice(), |row| {
                let mode_s: String = row.get(9)?;
                let mode = match mode_s.as_str() {
                    "ask" => VoiceMode::Ask,
                    "translate" => VoiceMode::Translate,
                    _ => VoiceMode::Dictation,
                };
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    context_label: row.get(2)?,
                    context_family: ContextFamily::from_db(&row.get::<_, String>(3)?),
                    provider_kind: row.get(4)?,
                    raw_text: row.get(5)?,
                    polished_text: row.get(6)?,
                    language: row.get(7)?,
                    duration_ms: row.get(8)?,
                    mode,
                    answer_text: row.get(10)?,
                    output_status: row.get(11)?,
                    output_error: row.get(12)?,
                    has_audio: row.get(13)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_history_audio(&self, history_id: i64) -> Result<Option<Vec<u8>>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let data = conn
            .query_row(
                "SELECT wav_bytes FROM history_audio WHERE history_id = ?1",
                params![history_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(data)
    }

    pub fn update_history_text(
        &self,
        history_id: i64,
        raw_text: &str,
        polished_text: &str,
    ) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute(
            "UPDATE history SET raw_text = ?1, polished_text = ?2 WHERE id = ?3",
            params![raw_text, polished_text, history_id],
        )?;
        Ok(())
    }

    pub fn latest_dictation_text(&self) -> Result<Option<String>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let text = conn
            .query_row(
                "SELECT polished_text FROM history
                 WHERE mode IN ('dictation', 'translate') AND length(trim(polished_text)) > 0
                 ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        Ok(text)
    }

    pub fn delete_history(&self, id: i64) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn prune_history(&self, max_entries: u32, retention_days: u32) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        if retention_days > 0 {
            let cutoff = (chrono::Utc::now() - chrono::Duration::days(i64::from(retention_days)))
                .to_rfc3339();
            conn.execute("DELETE FROM history WHERE created_at < ?1", params![cutoff])?;
        }
        if max_entries > 0 {
            conn.execute(
                "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY id DESC LIMIT ?1)",
                params![i64::from(max_entries)],
            )?;
        }
        Ok(())
    }

    pub fn list_dictionary(&self) -> Result<Vec<String>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let mut stmt = conn.prepare("SELECT word FROM dictionary ORDER BY id DESC")?;
        let words = stmt
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(words)
    }

    pub fn add_dictionary_word(&self, word: &str) -> Result<bool, AppError> {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let changed = conn.execute(
            "INSERT OR IGNORE INTO dictionary (word) VALUES (?1)",
            params![trimmed],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_dictionary_word(&self, word: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute("DELETE FROM dictionary WHERE word = ?1", params![word])?;
        Ok(())
    }

    pub fn list_correction_rules(&self) -> Result<Vec<CorrectionRule>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, pattern, replacement, enabled FROM correction_rules ORDER BY id DESC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(CorrectionRule {
                    id: row.get(0)?,
                    pattern: row.get(1)?,
                    replacement: row.get(2)?,
                    enabled: row.get::<_, i64>(3)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn add_correction_rule(&self, pattern: &str, replacement: &str) -> Result<i64, AppError> {
        let pat = pattern.trim();
        let rep = replacement.trim();
        if pat.is_empty() || rep.is_empty() {
            return Err(AppError::Config(
                "Pattern and replacement cannot be empty".into(),
            ));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO correction_rules (pattern, replacement, enabled) VALUES (?1, ?2, 1)",
            params![pat, rep],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn toggle_correction_rule(&self, id: i64, enabled: bool) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute(
            "UPDATE correction_rules SET enabled = ?1 WHERE id = ?2",
            params![i64::from(enabled), id],
        )?;
        Ok(())
    }

    pub fn delete_correction_rule(&self, id: i64) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute("DELETE FROM correction_rules WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_app_mappings(&self) -> Result<Vec<AppMapping>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT app_identifier, display_name, family, custom_scene_id
             FROM app_mappings ORDER BY display_name ASC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AppMapping {
                    app_identifier: row.get(0)?,
                    display_name: row.get(1)?,
                    family: ContextFamily::from_db(&row.get::<_, String>(2)?),
                    custom_scene_id: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn upsert_app_mapping(&self, mapping: &AppMapping) -> Result<(), AppError> {
        let id = mapping.app_identifier.trim();
        if id.is_empty() {
            return Err(AppError::Config("App identifier cannot be empty".into()));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute(
            "INSERT INTO app_mappings (app_identifier, display_name, family, custom_scene_id)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(app_identifier) DO UPDATE SET
                display_name = excluded.display_name,
                family = excluded.family,
                custom_scene_id = excluded.custom_scene_id",
            params![
                id,
                mapping.display_name.trim(),
                mapping.family.as_str(),
                mapping.custom_scene_id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_app_mapping(&self, app_identifier: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        conn.execute(
            "DELETE FROM app_mappings WHERE app_identifier = ?1",
            params![app_identifier],
        )?;
        Ok(())
    }

    pub fn stats_snapshot(&self) -> Result<StatsSnapshot, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Storage("Database lock poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT created_at, polished_text, duration_ms FROM history ORDER BY id ASC",
        )?;
        let mut total_sessions = 0u64;
        let mut total_words = 0u64;
        let mut total_duration_ms = 0u64;
        let mut by_day: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
        let mut active_dates = HashSet::new();

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;

        for row in rows {
            let (created_at, text, duration_ms) = row?;
            total_sessions += 1;
            total_duration_ms += duration_ms.max(0) as u64;
            let words = count_words(&text);
            total_words += words;
            if let Some(date_part) = created_at.get(..10) {
                *by_day.entry(date_part.to_string()).or_default() += words;
                active_dates.insert(date_part.to_string());
            }
        }

        let today = chrono::Local::now().date_naive();
        let mut streak_days = 0u64;
        let mut cursor = today;
        loop {
            let key = cursor.format("%Y-%m-%d").to_string();
            if active_dates.contains(&key) {
                streak_days += 1;
                cursor -= chrono::Duration::days(1);
            } else if cursor == today {
                // Allow streak from yesterday if user hasn't spoken yet today
                cursor -= chrono::Duration::days(1);
                let yest = cursor.format("%Y-%m-%d").to_string();
                if active_dates.contains(&yest) {
                    streak_days += 1;
                    cursor -= chrono::Duration::days(1);
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let daily_activity = by_day
            .into_iter()
            .map(|(date, words)| DailyActivity { date, words })
            .collect();

        Ok(StatsSnapshot {
            total_sessions,
            total_words,
            total_duration_ms,
            streak_days,
            daily_activity,
        })
    }
}

pub fn count_words(text: &str) -> u64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let whitespace_words = trimmed.split_whitespace().count() as u64;
    let cjk_chars = trimmed
        .chars()
        .filter(|c| {
            ('\u{4E00}'..='\u{9FFF}').contains(c)
                || ('\u{AC00}'..='\u{D7AF}').contains(c)
                || ('\u{3040}'..='\u{30FF}').contains(c)
        })
        .count() as u64;
    whitespace_words.max(cjk_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_dictionary_and_rules_crud() {
        let db = Database::open_in_memory().unwrap();
        let id = db
            .insert_history(
                "General",
                ContextFamily::General,
                "apple-speech",
                "hello world",
                "Hello, world.",
                Some("en"),
                1200,
                VoiceMode::Dictation,
                None,
                "ok",
                None,
                Some(b"RIFFWAVE"),
            )
            .unwrap();
        let items = db.list_history("", None, 50).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].has_audio);
        assert_eq!(
            db.get_history_audio(id).unwrap().as_deref(),
            Some(b"RIFFWAVE".as_slice())
        );

        assert!(db.add_dictionary_word("OpenTypeless").unwrap());
        assert!(!db.add_dictionary_word("OpenTypeless").unwrap());
        assert_eq!(db.list_dictionary().unwrap(), vec!["OpenTypeless"]);

        let rule_id = db.add_correction_rule("yap", "Yap").unwrap();
        db.toggle_correction_rule(rule_id, false).unwrap();
        assert!(!db.list_correction_rules().unwrap()[0].enabled);

        let stats = db.stats_snapshot().unwrap();
        assert_eq!(stats.total_sessions, 1);
        assert_eq!(stats.total_words, 2);
    }
}
