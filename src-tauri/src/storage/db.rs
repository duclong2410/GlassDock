//! Local-first SQLite store at `%APPDATA%\glassdock\glassdock.db`.

use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub struct Db {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: i64,
    pub list_id: String,
    pub text: String,
    pub done: bool,
    pub position: i64,
    pub created_at: i64,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("glassdock")
}

/// One-time safe copy-only migration from a prior personal `lucent-safe` profile (`%APPDATA%\lucent-safe`).
/// Never removes or modifies source files, and never reads upstream `lucent`, `WinGlass`, or `WinGloss` data.
pub fn migrate_from_lucent_safe(src_dir: &Path, dst_dir: &Path) {
    let dst_db = dst_dir.join("glassdock.db");
    let src_db = src_dir.join("lucent-safe.db");
    if dst_db.exists() || !src_db.is_file() {
        return;
    }
    let _ = std::fs::create_dir_all(dst_dir);
    if std::fs::copy(&src_db, &dst_db).is_ok() {
        for suffix in ["-wal", "-shm"] {
            let src_extra = src_dir.join(format!("lucent-safe.db{suffix}"));
            let dst_extra = dst_dir.join(format!("glassdock.db{suffix}"));
            if src_extra.is_file() {
                let _ = std::fs::copy(&src_extra, &dst_extra);
            }
        }
    }
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
CREATE TABLE IF NOT EXISTS kv (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS notes (
    note_id    TEXT PRIMARY KEY,
    content    TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS todos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    list_id    TEXT NOT NULL,
    text       TEXT NOT NULL,
    done       INTEGER NOT NULL DEFAULT 0,
    position   INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS todos_list ON todos(list_id, position);
"#;

/// Copies every row a table scan can read into a fresh file, then swaps it in; the damaged file stays beside it as
/// `lucent-safe.db.damaged-<time>`. Rows only the broken index still knew are lost (they were unreadable anyway).
fn rebuild(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let fresh = path.with_extension("db.rebuild");
    let _ = std::fs::remove_file(&fresh);
    {
        let conn = Connection::open(&fresh)?;
        conn.execute_batch(SCHEMA)?;
        conn.execute("ATTACH ?1 AS old", params![path.to_string_lossy()])?;
        // `WHERE` turns off SQLite's bulk-copy shortcut, which would copy the broken index pages along.
        for table in ["kv", "notes", "todos"] {
            if let Err(err) = conn.execute(&format!("INSERT OR IGNORE INTO main.{table} SELECT * FROM old.{table} NOT INDEXED WHERE true"), []) {
                eprintln!("[lucent-safe] {table} could not be recovered: {err}");
            }
        }
        conn.execute_batch("DETACH old")?;
    }
    let with = |p: &std::path::Path, suffix: &str| {
        let mut s = p.as_os_str().to_owned();
        s.push(suffix);
        PathBuf::from(s)
    };
    let damaged = with(path, &format!(".damaged-{}", now_ts()));
    // The old WAL must leave with its db: replayed onto the fresh file it would corrupt it again.
    for suffix in ["-wal", "-shm"] {
        if with(path, suffix).exists() {
            std::fs::rename(with(path, suffix), with(&damaged, suffix))?;
        }
    }
    if let Err(err) = std::fs::rename(path, &damaged) {
        for suffix in ["-wal", "-shm"] {
            let _ = std::fs::rename(with(&damaged, suffix), with(path, suffix));
        }
        return Err(err.into());
    }
    std::fs::rename(&fresh, path)?;
    Ok(())
}

fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

impl Db {
    pub fn open() -> rusqlite::Result<Db> {
        let dir = data_dir();
        if let Some(base) = std::env::var_os("APPDATA") {
            migrate_from_lucent_safe(&PathBuf::from(base).join("lucent-safe"), &dir);
        }
        let _ = std::fs::create_dir_all(&dir);
        Self::open_file(&dir.join("glassdock.db"))
    }

    /// Rebuilds a damaged SQLite file from every row a table scan can still read.
    fn open_file(path: &std::path::Path) -> rusqlite::Result<Db> {
        let mut conn = Connection::open(path)?;
        let healthy = conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)).is_ok_and(|s| s == "ok");
        if !healthy {
            drop(conn);
            if let Err(err) = rebuild(path) {
                eprintln!("[glassdock] could not rebuild the damaged database: {err}");
            }
            conn = Connection::open(path)?;
        }
        conn.execute_batch(SCHEMA)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    // ---------- key/value ----------

    pub fn kv_get(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock();
        conn.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn kv_set(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO kv(key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now_ts()],
        )?;
        Ok(())
    }

    // ---------- notes ----------

    pub fn get_note(&self, note_id: &str) -> String {
        let conn = self.conn.lock();
        conn.query_row("SELECT content FROM notes WHERE note_id = ?1", params![note_id], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn save_note(&self, note_id: &str, content: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO notes(note_id, content, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(note_id) DO UPDATE SET content = excluded.content, updated_at = excluded.updated_at",
            params![note_id, content, now_ts()],
        )?;
        Ok(())
    }

    // ---------- todos ----------

    pub fn list_todos(&self, list_id: &str) -> rusqlite::Result<Vec<Todo>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, list_id, text, done, position, created_at FROM todos
             WHERE list_id = ?1 ORDER BY done ASC, position ASC, id ASC",
        )?;
        let rows = stmt.query_map(params![list_id], |r| {
            Ok(Todo {
                id: r.get(0)?,
                list_id: r.get(1)?,
                text: r.get(2)?,
                done: r.get::<_, i64>(3)? != 0,
                position: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn add_todo(&self, list_id: &str, text: &str) -> rusqlite::Result<i64> {
        let conn = self.conn.lock();
        let next: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM todos WHERE list_id = ?1",
            params![list_id],
            |r| r.get(0),
        )?;
        conn.execute(
            "INSERT INTO todos(list_id, text, done, position, created_at) VALUES (?1, ?2, 0, ?3, ?4)",
            params![list_id, text, next, now_ts()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn set_todo_done(&self, id: i64, done: bool) -> rusqlite::Result<()> {
        let conn = self.conn.lock();
        conn.execute("UPDATE todos SET done = ?2 WHERE id = ?1", params![id, done as i64])?;
        Ok(())
    }

    pub fn delete_todo(&self, id: i64) -> rusqlite::Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_done_todos(&self, list_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM todos WHERE list_id = ?1 AND done = 1", params![list_id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Db, migrate_from_lucent_safe};

    #[test]
    fn copy_only_migration_preserves_lucent_safe_source_and_does_not_overwrite() {
        let root = std::env::temp_dir().join(format!("glassdock-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("lucent-safe");
        let dst = root.join("glassdock");
        std::fs::create_dir_all(&src).unwrap();
        {
            let old = Db::open_file(&src.join("lucent-safe.db")).unwrap();
            old.kv_set("settings", "{\"theme\":\"liquid-glass\"}").unwrap();
            old.kv_set("pinned_apps", "[{\"name\":\"VSCode\"}]").unwrap();
        }
        migrate_from_lucent_safe(&src, &dst);
        assert!(src.join("lucent-safe.db").is_file(), "rollback backup preserved");
        let migrated = Db::open_file(&dst.join("glassdock.db")).unwrap();
        assert_eq!(migrated.kv_get("settings").as_deref(), Some("{\"theme\":\"liquid-glass\"}"));
        assert_eq!(migrated.kv_get("pinned_apps").as_deref(), Some("[{\"name\":\"VSCode\"}]"));
        migrated.kv_set("settings", "{\"theme\":\"frosted\"}").unwrap();
        drop(migrated);
        migrate_from_lucent_safe(&src, &dst);
        let after = Db::open_file(&dst.join("glassdock.db")).unwrap();
        assert_eq!(after.kv_get("settings").as_deref(), Some("{\"theme\":\"frosted\"}"));
        drop(after);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_db_is_rebuilt_and_keeps_its_readable_rows() {
        let root = std::env::temp_dir().join(format!("glassdock-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("glassdock.db");
        {
            let db = Db::open_file(&path).unwrap();
            db.kv_set("settings", "{\"theme\":\"black\"}").unwrap();
            db.kv_set("layout", "[]").unwrap();
            // Damage it: the kv key index now points at the notes index (empty).
            let conn = db.conn.lock();
            let notes_root: i64 = conn
                .query_row("SELECT rootpage FROM sqlite_master WHERE name = 'sqlite_autoindex_notes_1'", [], |r| r.get(0))
                .unwrap();
            conn.execute_batch(&format!(
                "PRAGMA writable_schema = ON; UPDATE sqlite_master SET rootpage = {notes_root} WHERE name = 'sqlite_autoindex_kv_1'; PRAGMA writable_schema = OFF;"
            ))
            .unwrap();
        }
        let raw = rusqlite::Connection::open(&path).unwrap();
        assert!(raw.query_row("SELECT value FROM kv WHERE key = 'settings'", [], |r| r.get::<_, String>(0)).is_err());
        drop(raw);
        let db = Db::open_file(&path).unwrap();
        assert_eq!(db.kv_get("settings").as_deref(), Some("{\"theme\":\"black\"}"));
        db.kv_set("settings", "{}").unwrap();
        assert_eq!(db.kv_get("layout").as_deref(), Some("[]"));
        assert!(std::fs::read_dir(&root)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().starts_with("glassdock.db.damaged-")));
        drop(db);
        let _ = std::fs::remove_dir_all(&root);
    }
}
