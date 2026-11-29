use sqlx::{migrate::MigrateDatabase, sqlite::SqlitePoolOptions, Sqlite, SqlitePool};
use std::fs;
use tauri::AppHandle;
use tauri::Manager;

pub struct Database {
    pub pool: SqlitePool,
}

const CURRENT_SCHEMA_VERSION: i64 = 3;

async fn migrate_schema(pool: &SqlitePool) -> Result<(), String> {
    let schema_version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(pool)
        .await
        .map_err(|e| format!("Failed to read database schema version: {}", e))?;

    if schema_version > CURRENT_SCHEMA_VERSION {
        return Err(format!(
            "Database schema version {schema_version} is newer than supported version {CURRENT_SCHEMA_VERSION}"
        ));
    }

    let mut transaction = pool
        .begin()
        .await
        .map_err(|e| format!("Failed to start database migration: {}", e))?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS todos (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            remind_time TEXT,
            completed BOOLEAN NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            notified BOOLEAN NOT NULL DEFAULT 0
        )",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to create todos table: {}", e))?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS notes (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            content TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to create notes table: {}", e))?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS app_metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to create app metadata table: {}", e))?;

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_notes_updated_at
         ON notes (updated_at DESC)",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to create notes index: {}", e))?;

    let has_notified_column: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('todos') WHERE name = 'notified'",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to inspect todos schema: {}", e))?;

    if has_notified_column == 0 {
        sqlx::query("ALTER TABLE todos ADD COLUMN notified BOOLEAN NOT NULL DEFAULT 0")
            .execute(&mut *transaction)
            .await
            .map_err(|e| format!("Failed to add todos.notified column: {}", e))?;
    }

    sqlx::query(
        "CREATE INDEX IF NOT EXISTS idx_todos_reminders
         ON todos (completed, notified, remind_time)",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to create reminder index: {}", e))?;

    sqlx::query(&format!("PRAGMA user_version = {CURRENT_SCHEMA_VERSION}"))
        .execute(&mut *transaction)
        .await
        .map_err(|e| format!("Failed to record database schema version: {}", e))?;

    transaction
        .commit()
        .await
        .map_err(|e| format!("Failed to commit database migration: {}", e))
}

pub async fn init_db(app: &AppHandle) -> Result<Database, String> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir).map_err(|e| format!("Failed to create app dir: {}", e))?;
    }

    let db_path = app_dir.join("silto.db");
    let db_url = format!("sqlite:{}", db_path.to_string_lossy());

    let database_exists = Sqlite::database_exists(&db_url)
        .await
        .map_err(|e| format!("Failed to check database: {}", e))?;

    if !database_exists {
        Sqlite::create_database(&db_url)
            .await
            .map_err(|e| format!("Failed to create database: {}", e))?;
    }

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .map_err(|e| format!("Failed to connect to database: {}", e))?;

    migrate_schema(&pool).await?;

    Ok(Database { pool })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn creates_current_schema_and_records_version() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory database should open");

        migrate_schema(&pool)
            .await
            .expect("schema migration should succeed");

        let version: i64 = sqlx::query_scalar("PRAGMA user_version")
            .fetch_one(&pool)
            .await
            .expect("schema version should be readable");
        let notified: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pragma_table_info('todos') WHERE name = 'notified'",
        )
        .fetch_one(&pool)
        .await
        .expect("todos schema should be readable");

        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        assert_eq!(notified, 1);
    }

    #[tokio::test]
    async fn upgrades_legacy_todos_schema() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("in-memory database should open");

        sqlx::query(
            "CREATE TABLE todos (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                content TEXT NOT NULL,
                remind_time TEXT,
                completed BOOLEAN NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .expect("legacy todos table should be created");

        migrate_schema(&pool)
            .await
            .expect("legacy migration should succeed");

        let notified: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pragma_table_info('todos') WHERE name = 'notified'",
        )
        .fetch_one(&pool)
        .await
        .expect("upgraded schema should be readable");

        assert_eq!(notified, 1);
    }
}
