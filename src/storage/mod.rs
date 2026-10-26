use rusqlite::{Connection, Result, params};
use std::path::{Path, PathBuf};
use std::fs;
use uuid::Uuid;

pub struct Storage {
    conn: Connection,
    basket_path: PathBuf,
}

impl Storage {
    pub fn new() -> Result<Self> {
        let home = std::env::var("HOME").expect("HOME env var not set");
        let db_path = PathBuf::from(&home).join(".local/share/dynamic-island/tasks.db");
        let basket_path = PathBuf::from(&home).join(".cache/dynamic-island/basket/");

        fs::create_dir_all(db_path.parent().unwrap()).expect("Failed to create db dir");
        fs::create_dir_all(&basket_path).expect("Failed to create basket dir");

        let conn = Connection::open(db_path)?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY,
                content TEXT NOT NULL,
                completed BOOLEAN NOT NULL DEFAULT 0,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS basket (
                id INTEGER PRIMARY KEY,
                original_path TEXT NOT NULL,
                original_name TEXT NOT NULL,
                temp_path TEXT NOT NULL,
                size INTEGER,
                added_at DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;

        Ok(Storage { conn, basket_path })
    }

    // Tasks

    pub fn add_task(&self, content: &str) -> Result<i64> {
        self.conn.execute("INSERT INTO tasks (content) VALUES (?)", [content])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_tasks(&self) -> Result<Vec<(i64, String, bool)>> {
        let mut stmt = self.conn.prepare("SELECT id, content, completed FROM tasks ORDER BY created_at DESC")?;
        let tasks = stmt.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(tasks)
    }

    pub fn toggle_task(&self, id: i64, completed: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks SET completed = ?1 WHERE id = ?2",
            params![completed, id],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?", [id])?;
        Ok(())
    }

    // Basket

    pub fn add_file_to_basket(&self, source: &Path) -> Result<i64> {
        let original_name = source.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        let original_path = source.to_string_lossy().to_string();
        let size = fs::metadata(source).ok().map(|m| m.len() as i64);

        let temp_id = Uuid::new_v4().to_string();
        let temp_filename = format!("{}_{}", temp_id, original_name);
        let temp_path = self.basket_path.join(&temp_filename);

        fs::copy(source, &temp_path).map_err(|e| {
            rusqlite::Error::ToSqlConversionFailure(Box::new(e))
        })?;

        self.conn.execute(
            "INSERT INTO basket (original_path, original_name, temp_path, size)
             VALUES (?1, ?2, ?3, ?4)",
            params![original_path, original_name, temp_path.to_string_lossy().to_string(), size],
        )?;

        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_basket_items(&self) -> Result<Vec<(i64, String, PathBuf)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, original_name, temp_path FROM basket ORDER BY added_at DESC"
        )?;
        let items = stmt.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, PathBuf::from(row.get::<_, String>(2)?)))
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(items)
    }

    pub fn restore_file_from_basket(&self, id: i64) -> Result<()> {
        let (original_path, temp_path): (String, String) = self.conn.query_row(
            "SELECT original_path, temp_path FROM basket WHERE id = ?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let original = Path::new(&original_path);
        if let Some(parent) = original.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                rusqlite::Error::ToSqlConversionFailure(Box::new(e))
            })?;
        }

        fs::copy(&temp_path, &original_path).map_err(|e| {
            rusqlite::Error::ToSqlConversionFailure(Box::new(e))
        })?;

        fs::remove_file(&temp_path).ok();
        self.conn.execute("DELETE FROM basket WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn remove_file_from_basket(&self, id: i64) -> Result<()> {
        let temp_path: String = self.conn.query_row(
            "SELECT temp_path FROM basket WHERE id = ?",
            [id],
            |row| row.get(0),
        )?;

        fs::remove_file(&temp_path).ok();
        self.conn.execute("DELETE FROM basket WHERE id = ?", [id])?;
        Ok(())
    }
}
