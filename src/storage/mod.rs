//! Persistence: tasks in SQLite and the file basket on disk.
//!
//! - Database: `$XDG_DATA_HOME/iris/tasks.db`
//!   (`~/.local/share/iris/tasks.db` by default).
//! - Basket:   `$XDG_CACHE_HOME/iris/basket/`
//!   (`~/.cache/iris/basket/` by default).
//!
//! Data from the old `dynamic-island` directories is moved over on first run.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use uuid::Uuid;

#[derive(Debug)]
pub enum StorageError {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    NotFound(i64),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StorageError::Sql(e) => write!(f, "database error: {e}"),
            StorageError::Io(e) => write!(f, "file error: {e}"),
            StorageError::NotFound(id) => write!(f, "item {id} not found"),
        }
    }
}

impl std::error::Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(e: rusqlite::Error) -> Self {
        StorageError::Sql(e)
    }
}

impl From<std::io::Error> for StorageError {
    fn from(e: std::io::Error) -> Self {
        StorageError::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, StorageError>;

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: i64,
    pub content: String,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BasketItem {
    pub id: i64,
    pub name: String,
    pub original_path: PathBuf,
    pub stored_path: PathBuf,
    pub size: Option<u64>,
}

const APP_DIR: &str = "iris";
/// Directory name used before the project was renamed to Iris.
const LEGACY_APP_DIR: &str = "dynamic-island";

/// Moves `old` to `new` when only the old directory exists. Stored basket
/// paths keep pointing at the old location, so they are rewritten when the
/// database is opened (see [`Storage::fix_legacy_paths`]).
fn migrate_legacy_dir(old: &Path, new: &Path) {
    if old.is_dir() && !new.exists() {
        if let Err(e) = fs::rename(old, new) {
            eprintln!("[iris] could not move {} to {}: {e}", old.display(), new.display());
        }
    }
}

pub struct Storage {
    conn: Connection,
    basket_path: PathBuf,
}

impl Storage {
    /// Opens the storage at the standard XDG locations.
    pub fn new() -> Result<Self> {
        let data_dir = gtk4::glib::user_data_dir().join(APP_DIR);
        let cache_dir = gtk4::glib::user_cache_dir().join(APP_DIR);
        migrate_legacy_dir(&gtk4::glib::user_data_dir().join(LEGACY_APP_DIR), &data_dir);
        migrate_legacy_dir(&gtk4::glib::user_cache_dir().join(LEGACY_APP_DIR), &cache_dir);
        Self::open_at(&data_dir.join("tasks.db"), &cache_dir.join("basket"))
    }

    pub fn open_at(db_path: &Path, basket_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir_all(basket_path)?;

        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY,
                content TEXT NOT NULL,
                completed BOOLEAN NOT NULL DEFAULT 0,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS basket (
                id INTEGER PRIMARY KEY,
                original_path TEXT NOT NULL,
                original_name TEXT NOT NULL,
                temp_path TEXT NOT NULL,
                size INTEGER,
                added_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );",
        )?;

        let storage = Storage {
            conn,
            basket_path: basket_path.to_path_buf(),
        };
        storage.fix_legacy_paths()?;
        storage.prune_missing_basket_files()?;
        Ok(storage)
    }

    // ---------------------------------------------------------------- Tasks

    pub fn add_task(&self, content: &str) -> Result<i64> {
        self.conn
            .execute("INSERT INTO tasks (content) VALUES (?1)", [content.trim()])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Pending tasks first, newest first within each group.
    pub fn get_tasks(&self) -> Result<Vec<Task>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, content, completed FROM tasks ORDER BY completed ASC, id DESC")?;
        let tasks = stmt
            .query_map([], |row| {
                Ok(Task {
                    id: row.get(0)?,
                    content: row.get(1)?,
                    completed: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(tasks)
    }

    pub fn pending_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM tasks WHERE completed = 0", [], |r| r.get(0))?)
    }

    pub fn set_task_completed(&self, id: i64, completed: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks SET completed = ?1 WHERE id = ?2",
            params![completed, id],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_completed(&self) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM tasks WHERE completed = 1", [])?)
    }

    // --------------------------------------------------------------- Basket

    /// Copies `source` (a file or a directory) into the basket.
    pub fn add_file_to_basket(&self, source: &Path) -> Result<i64> {
        let source = source.canonicalize()?;
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "unknown".into());

        let stored = self
            .basket_path
            .join(format!("{}_{}", Uuid::new_v4().simple(), name));
        copy_recursive(&source, &stored)?;
        let size = path_size(&stored);

        let inserted = self.conn.execute(
            "INSERT INTO basket (original_path, original_name, temp_path, size)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                source.to_string_lossy(),
                name,
                stored.to_string_lossy(),
                size.map(|s| s as i64)
            ],
        );
        if let Err(e) = inserted {
            remove_path(&stored);
            return Err(e.into());
        }
        Ok(self.conn.last_insert_rowid())
    }

    pub fn get_basket_items(&self) -> Result<Vec<BasketItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, original_name, original_path, temp_path, size
             FROM basket ORDER BY id DESC",
        )?;
        let items = stmt
            .query_map([], |row| {
                Ok(BasketItem {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    original_path: PathBuf::from(row.get::<_, String>(2)?),
                    stored_path: PathBuf::from(row.get::<_, String>(3)?),
                    size: row.get::<_, Option<i64>>(4)?.map(|s| s as u64),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items)
    }

    fn basket_item(&self, id: i64) -> Result<BasketItem> {
        self.get_basket_items()?
            .into_iter()
            .find(|i| i.id == id)
            .ok_or(StorageError::NotFound(id))
    }

    /// Moves the item back to its original location. If something already
    /// exists there, a non-clashing name such as `file (1).txt` is used.
    /// Returns the path the item was restored to.
    pub fn restore_file_from_basket(&self, id: i64) -> Result<PathBuf> {
        let item = self.basket_item(id)?;
        if let Some(parent) = item.original_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let dest = unique_destination(&item.original_path);

        if fs::rename(&item.stored_path, &dest).is_err() {
            // Different filesystem: copy, then delete.
            copy_recursive(&item.stored_path, &dest)?;
            remove_path(&item.stored_path);
        }
        self.conn.execute("DELETE FROM basket WHERE id = ?1", [id])?;
        Ok(dest)
    }

    pub fn remove_file_from_basket(&self, id: i64) -> Result<()> {
        let item = self.basket_item(id)?;
        remove_path(&item.stored_path);
        self.conn.execute("DELETE FROM basket WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Points basket rows stored under the legacy cache directory at the
    /// current one (after [`migrate_legacy_dir`] moved the files).
    fn fix_legacy_paths(&self) -> Result<()> {
        for item in self.get_basket_items()? {
            if item.stored_path.exists() {
                continue;
            }
            let Some(name) = item.stored_path.file_name() else { continue };
            let candidate = self.basket_path.join(name);
            if candidate.exists() {
                self.conn.execute(
                    "UPDATE basket SET temp_path = ?1 WHERE id = ?2",
                    params![candidate.to_string_lossy(), item.id],
                )?;
            }
        }
        Ok(())
    }

    /// Drops database rows whose cached copy was deleted (e.g. cache cleaned).
    fn prune_missing_basket_files(&self) -> Result<()> {
        for item in self.get_basket_items()? {
            if !item.stored_path.exists() {
                self.conn
                    .execute("DELETE FROM basket WHERE id = ?1", [item.id])?;
            }
        }
        Ok(())
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(src, dst).map(|_| ())
    }
}

fn remove_path(path: &Path) {
    let _ = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
}

fn path_size(path: &Path) -> Option<u64> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.is_dir() {
        let mut total = 0;
        for entry in fs::read_dir(path).ok()? {
            total += path_size(&entry.ok()?.path()).unwrap_or(0);
        }
        Some(total)
    } else {
        Some(meta.len())
    }
}

fn unique_destination(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    (1..)
        .map(|n| parent.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("infinite iterator")
}

/// Human readable size, e.g. `1.4 MB`.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("island-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn storage(dir: &TempDir) -> Storage {
        Storage::open_at(&dir.0.join("db/tasks.db"), &dir.0.join("basket")).unwrap()
    }

    #[test]
    fn task_lifecycle() {
        let dir = TempDir::new();
        let s = storage(&dir);
        let a = s.add_task("  first ").unwrap();
        let b = s.add_task("second").unwrap();
        assert_eq!(s.pending_count().unwrap(), 2);

        s.set_task_completed(b, true).unwrap();
        let tasks = s.get_tasks().unwrap();
        assert_eq!(tasks[0].id, a, "pending tasks are listed first");
        assert_eq!(tasks[0].content, "first");
        assert!(tasks[1].completed);
        assert_eq!(s.pending_count().unwrap(), 1);

        assert_eq!(s.clear_completed().unwrap(), 1);
        s.delete_task(a).unwrap();
        assert!(s.get_tasks().unwrap().is_empty());
    }

    #[test]
    fn basket_add_remove_restore() {
        let dir = TempDir::new();
        let s = storage(&dir);
        let src = dir.0.join("notes.txt");
        fs::write(&src, "hello").unwrap();

        let id = s.add_file_to_basket(&src).unwrap();
        let items = s.get_basket_items().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "notes.txt");
        assert_eq!(items[0].size, Some(5));
        assert!(items[0].stored_path.exists());

        // Original still exists: restoring must not overwrite it.
        let restored = s.restore_file_from_basket(id).unwrap();
        assert_eq!(restored, dir.0.join("notes (1).txt"));
        assert_eq!(fs::read_to_string(&restored).unwrap(), "hello");
        assert!(s.get_basket_items().unwrap().is_empty());

        let id = s.add_file_to_basket(&src).unwrap();
        let stored = s.get_basket_items().unwrap()[0].stored_path.clone();
        s.remove_file_from_basket(id).unwrap();
        assert!(!stored.exists());
    }

    #[test]
    fn basket_directories() {
        let dir = TempDir::new();
        let s = storage(&dir);
        let src = dir.0.join("folder");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sub/a.txt"), "abc").unwrap();

        let id = s.add_file_to_basket(&src).unwrap();
        assert_eq!(s.get_basket_items().unwrap()[0].size, Some(3));
        fs::remove_dir_all(&src).unwrap();
        let restored = s.restore_file_from_basket(id).unwrap();
        assert_eq!(restored, src);
        assert_eq!(fs::read_to_string(src.join("sub/a.txt")).unwrap(), "abc");
    }

    #[test]
    fn legacy_basket_paths_are_rewritten() {
        let dir = TempDir::new();
        let old_basket = dir.0.join("old/basket");
        let s = Storage::open_at(&dir.0.join("old/tasks.db"), &old_basket).unwrap();
        let src = dir.0.join("a.txt");
        fs::write(&src, "x").unwrap();
        s.add_file_to_basket(&src).unwrap();
        drop(s);

        migrate_legacy_dir(&dir.0.join("old"), &dir.0.join("new"));
        let s = Storage::open_at(&dir.0.join("new/tasks.db"), &dir.0.join("new/basket")).unwrap();
        let items = s.get_basket_items().unwrap();
        assert_eq!(items.len(), 1, "item survives the move");
        assert!(items[0].stored_path.starts_with(dir.0.join("new/basket")));
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1_400_000), "1.4 MB");
    }
}
