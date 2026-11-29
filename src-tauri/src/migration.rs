use crate::db::Database;
use crate::models::{Note, Todo};
use std::collections::HashMap;
use std::fs;
use tauri::{AppHandle, Manager};

pub async fn check_and_migrate_from_json(app: &AppHandle, db: &Database) -> Result<(), String> {
    let migration_completed: Option<String> =
        sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = 'legacy_store_migrated'")
            .fetch_optional(&db.pool)
            .await
            .map_err(|e| format!("Failed to read legacy migration state: {}", e))?;

    if migration_completed.is_some() {
        return Ok(());
    }

    let todos_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todos")
        .fetch_one(&db.pool)
        .await
        .map_err(|e| format!("Failed to count todos: {}", e))?;

    let notes_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM notes")
        .fetch_one(&db.pool)
        .await
        .map_err(|e| format!("Failed to count notes: {}", e))?;

    println!(
        "Checking for legacy store.json (todos: {}, notes: {}).",
        todos_count, notes_count
    );

    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;
    let store_path = app_dir.join("store.json");

    if !store_path.exists() {
        println!("No legacy store.json found. Skipping migration.");
        return Ok(());
    }

    let content =
        fs::read_to_string(&store_path).map_err(|e| format!("Failed to read store.json: {}", e))?;

    let store_data: HashMap<String, serde_json::Value> =
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse store.json: {}", e))?;

    let todos = if todos_count == 0 {
        store_data
            .get("todos")
            .map(|value| serde_json::from_value::<Vec<Todo>>(value.clone()))
            .transpose()
            .map_err(|e| format!("Failed to parse legacy todos: {}", e))?
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let notes = if notes_count == 0 {
        store_data
            .get("notes")
            .map(|value| serde_json::from_value::<Vec<Note>>(value.clone()))
            .transpose()
            .map_err(|e| format!("Failed to parse legacy notes: {}", e))?
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    println!(
        "Migrating {} todos and {} notes...",
        todos.len(),
        notes.len()
    );

    let mut transaction = db
        .pool
        .begin()
        .await
        .map_err(|e| format!("Failed to start legacy data migration: {}", e))?;

    for todo in todos {
        sqlx::query(
            "INSERT INTO todos (id, title, content, remind_time, completed, created_at, notified) VALUES (?, ?, ?, ?, ?, ?, 0)",
        )
        .bind(todo.id)
        .bind(todo.title)
        .bind(todo.content)
        .bind(todo.remind_time.map(|d| d.to_rfc3339()))
        .bind(todo.completed)
        .bind(todo.created_at.to_rfc3339())
        .execute(&mut *transaction)
        .await
        .map_err(|e| format!("Failed to insert old todo: {}", e))?;
    }

    for note in notes {
        sqlx::query(
            "INSERT INTO notes (id, title, content, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(note.id)
        .bind(note.title)
        .bind(note.content)
        .bind(note.created_at.to_rfc3339())
        .bind(note.updated_at.to_rfc3339())
        .execute(&mut *transaction)
        .await
        .map_err(|e| format!("Failed to insert old note: {}", e))?;
    }

    sqlx::query(
        "INSERT INTO app_metadata (key, value) VALUES ('legacy_store_migrated', '1')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .execute(&mut *transaction)
    .await
    .map_err(|e| format!("Failed to record legacy migration state: {}", e))?;

    transaction
        .commit()
        .await
        .map_err(|e| format!("Failed to commit legacy data migration: {}", e))?;

    println!("Migration completed successfully.");
    Ok(())
}
