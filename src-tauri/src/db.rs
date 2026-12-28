use crate::models::{DownloadOptions, DownloadPreset, HistoryItem, Job, JobLog, Settings};
use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path).context("open sqlite database")?;
        connection.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        let db = Self {
            connection: Mutex::new(connection),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.connection.lock().unwrap();
        conn.execute_batch(r#"
          CREATE TABLE IF NOT EXISTS schema_migrations(version INTEGER PRIMARY KEY);
          CREATE TABLE IF NOT EXISTS jobs(
            id TEXT PRIMARY KEY,url TEXT NOT NULL,source_id TEXT,title TEXT NOT NULL,status TEXT NOT NULL,
            stage TEXT NOT NULL,progress REAL NOT NULL DEFAULT 0,speed TEXT,eta TEXT,output_path TEXT,error TEXT,
            options_json TEXT NOT NULL,created_at TEXT NOT NULL,updated_at TEXT NOT NULL
          );
          CREATE TABLE IF NOT EXISTS downloads(
            id INTEGER PRIMARY KEY AUTOINCREMENT,extractor TEXT,media_id TEXT,canonical_url TEXT NOT NULL,
            title TEXT NOT NULL,uploader TEXT,output_path TEXT NOT NULL,completed_at TEXT NOT NULL,
            UNIQUE(extractor,media_id),UNIQUE(canonical_url)
          );
          CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY,value_json TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS download_presets(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL COLLATE NOCASE UNIQUE,
            options_json TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
          );
          CREATE TABLE IF NOT EXISTS source_cache(key TEXT PRIMARY KEY,payload_json TEXT NOT NULL,expires_at TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS job_logs(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            job_id TEXT NOT NULL,
            level TEXT NOT NULL,
            message TEXT NOT NULL,
            created_at TEXT NOT NULL,
            FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
          );
          CREATE INDEX IF NOT EXISTS idx_job_logs_job_id ON job_logs(job_id,id);
        "#)?;
        conn.execute("UPDATE jobs SET status='interrupted',stage='interrupted',updated_at=?1 WHERE status IN ('probing','downloading','postprocessing')", params![Utc::now().to_rfc3339()])?;
        Ok(())
    }

    pub fn upsert_job(&self, job: &Job) -> Result<()> {
        let conn = self.connection.lock().unwrap();
        conn.execute(r#"INSERT INTO jobs(id,url,source_id,title,status,stage,progress,speed,eta,output_path,error,options_json,created_at,updated_at)
          VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
          ON CONFLICT(id) DO UPDATE SET title=excluded.title,status=excluded.status,stage=excluded.stage,progress=excluded.progress,
          speed=excluded.speed,eta=excluded.eta,output_path=excluded.output_path,error=excluded.error,options_json=excluded.options_json,updated_at=excluded.updated_at"#,
          params![job.id,job.url,job.source_id,job.title,job.status,job.stage,job.progress,job.speed,job.eta,job.output_path,job.error,serde_json::to_string(&job.options)?,job.created_at,job.updated_at])?;
        Ok(())
    }

    pub fn list_jobs(&self) -> Result<Vec<Job>> {
        let conn = self.connection.lock().unwrap();
        let mut stmt=conn.prepare("SELECT id,url,source_id,title,status,stage,progress,speed,eta,output_path,error,options_json,created_at,updated_at FROM jobs ORDER BY created_at DESC")?;
        let rows = stmt.query_map([], |r| {
            let json: String = r.get(11)?;
            let options: DownloadOptions = serde_json::from_str(&json).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    json.len(),
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            Ok(Job {
                id: r.get(0)?,
                url: r.get(1)?,
                source_id: r.get(2)?,
                title: r.get(3)?,
                status: r.get(4)?,
                stage: r.get(5)?,
                progress: r.get(6)?,
                speed: r.get(7)?,
                eta: r.get(8)?,
                output_path: r.get(9)?,
                error: r.get(10)?,
                options,
                created_at: r.get(12)?,
                updated_at: r.get(13)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn find_job(&self, id: &str) -> Result<Option<Job>> {
        Ok(self.list_jobs()?.into_iter().find(|j| j.id == id))
    }

    pub fn add_job_log(&self, job_id: &str, level: &str, message: &str) -> Result<JobLog> {
        let created_at = Utc::now().to_rfc3339();
        let conn = self.connection.lock().unwrap();
        conn.execute(
            "INSERT INTO job_logs(job_id,level,message,created_at) VALUES(?1,?2,?3,?4)",
            params![job_id, level, message, created_at],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "DELETE FROM job_logs WHERE job_id=?1 AND id NOT IN (SELECT id FROM job_logs WHERE job_id=?1 ORDER BY id DESC LIMIT 2000)",
            params![job_id],
        )?;
        Ok(JobLog {
            id,
            job_id: job_id.to_string(),
            level: level.to_string(),
            message: message.to_string(),
            created_at,
        })
    }

    pub fn list_job_logs(&self, job_id: &str, limit: usize) -> Result<Vec<JobLog>> {
        let conn = self.connection.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id,job_id,level,message,created_at FROM job_logs WHERE job_id=?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let mut items: Vec<JobLog> = stmt
            .query_map(params![job_id, limit.clamp(1, 2000) as i64], |r| {
                Ok(JobLog {
                    id: r.get(0)?,
                    job_id: r.get(1)?,
                    level: r.get(2)?,
                    message: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        items.reverse();
        Ok(items)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let conn = self.connection.lock().unwrap();
        conn.execute("INSERT INTO settings(key,value_json) VALUES('app',?1) ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json",params![serde_json::to_string(settings)?])?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<Option<Settings>> {
        let conn = self.connection.lock().unwrap();
        let value: Option<String> = conn
            .query_row("SELECT value_json FROM settings WHERE key='app'", [], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(value.and_then(|v| serde_json::from_str(&v).ok()))
    }

    pub fn list_presets(&self) -> Result<Vec<DownloadPreset>> {
        let conn = self.connection.lock().unwrap();
        let mut statement = conn.prepare(
            "SELECT id,name,options_json,created_at,updated_at FROM download_presets ORDER BY name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |row| {
            let json: String = row.get(2)?;
            let options = serde_json::from_str(&json).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    json.len(),
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })?;
            Ok(DownloadPreset {
                id: row.get(0)?,
                name: row.get(1)?,
                options,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn create_preset(&self, name: &str, options: &DownloadOptions) -> Result<DownloadPreset> {
        let now = Utc::now().to_rfc3339();
        let conn = self.connection.lock().unwrap();
        conn.execute(
            "INSERT INTO download_presets(name,options_json,created_at,updated_at) VALUES(?1,?2,?3,?3)",
            params![name, serde_json::to_string(options)?, now],
        )?;
        let id = conn.last_insert_rowid();
        Ok(DownloadPreset {
            id,
            name: name.to_string(),
            options: options.clone(),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    pub fn update_preset(
        &self,
        id: i64,
        name: &str,
        options: &DownloadOptions,
    ) -> Result<DownloadPreset> {
        let now = Utc::now().to_rfc3339();
        let conn = self.connection.lock().unwrap();
        let changed = conn.execute(
            "UPDATE download_presets SET name=?2,options_json=?3,updated_at=?4 WHERE id=?1",
            params![id, name, serde_json::to_string(options)?, now],
        )?;
        if changed == 0 {
            anyhow::bail!("Preset not found")
        }
        let created_at = conn.query_row(
            "SELECT created_at FROM download_presets WHERE id=?1",
            params![id],
            |row| row.get(0),
        )?;
        Ok(DownloadPreset {
            id,
            name: name.to_string(),
            options: options.clone(),
            created_at,
            updated_at: now,
        })
    }

    pub fn delete_preset(&self, id: i64) -> Result<()> {
        let conn = self.connection.lock().unwrap();
        conn.execute("DELETE FROM download_presets WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn is_duplicate(
        &self,
        extractor: Option<&str>,
        media_id: Option<&str>,
        url: &str,
    ) -> Result<bool> {
        let conn = self.connection.lock().unwrap();
        let count: i64 = if extractor.is_some() && media_id.is_some() {
            conn.query_row(
                "SELECT COUNT(*) FROM downloads WHERE extractor=?1 AND media_id=?2",
                params![extractor, media_id],
                |r| r.get(0),
            )?
        } else {
            conn.query_row(
                "SELECT COUNT(*) FROM downloads WHERE canonical_url=?1",
                params![url],
                |r| r.get(0),
            )?
        };
        Ok(count > 0)
    }

    pub fn add_download(
        &self,
        extractor: Option<&str>,
        media_id: Option<&str>,
        url: &str,
        title: &str,
        uploader: Option<&str>,
        output: &str,
    ) -> Result<()> {
        let conn = self.connection.lock().unwrap();
        conn.execute("INSERT OR REPLACE INTO downloads(extractor,media_id,canonical_url,title,uploader,output_path,completed_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![extractor,media_id,url,title,uploader,output,Utc::now().to_rfc3339()])?;
        Ok(())
    }

    pub fn list_history(&self, filter: Option<&str>) -> Result<Vec<HistoryItem>> {
        let conn = self.connection.lock().unwrap();
        let query = if filter.unwrap_or("").is_empty() {
            "SELECT id,extractor,media_id,canonical_url,title,uploader,output_path,completed_at FROM downloads ORDER BY completed_at DESC"
        } else {
            "SELECT id,extractor,media_id,canonical_url,title,uploader,output_path,completed_at FROM downloads WHERE title LIKE ?1 OR uploader LIKE ?1 ORDER BY completed_at DESC"
        };
        let mut stmt = conn.prepare(query)?;
        let mapper = |r: &rusqlite::Row| {
            Ok(HistoryItem {
                id: r.get(0)?,
                extractor: r.get(1)?,
                media_id: r.get(2)?,
                canonical_url: r.get(3)?,
                title: r.get(4)?,
                uploader: r.get(5)?,
                output_path: r.get(6)?,
                completed_at: r.get(7)?,
            })
        };
        let items = if let Some(f) = filter.filter(|v| !v.is_empty()) {
            stmt.query_map(params![format!("%{f}%")], mapper)?
                .filter_map(Result::ok)
                .collect()
        } else {
            stmt.query_map([], mapper)?.filter_map(Result::ok).collect()
        };
        Ok(items)
    }

    pub fn remove_history(&self, id: i64) -> Result<()> {
        self.connection
            .lock()
            .unwrap()
            .execute("DELETE FROM downloads WHERE id=?1", params![id])?;
        Ok(())
    }
}

pub fn default_db_path(app_data: &Path) -> PathBuf {
    app_data.join("downall4k.sqlite3")
}
