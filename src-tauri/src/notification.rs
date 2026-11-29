use crate::db::Database;
use crate::models::Todo;
use chrono::Utc;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_notification::NotificationExt;

pub async fn check_reminders(app: AppHandle) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));

    loop {
        interval.tick().await;

        let now = Utc::now();
        let db_state: State<Database> = app.state();
        let todos = match sqlx::query_as::<_, Todo>(
            "SELECT * FROM todos
             WHERE completed = 0
               AND notified = 0
               AND remind_time IS NOT NULL
               AND remind_time <= ?
             LIMIT 100",
        )
        .bind(now)
        .fetch_all(&db_state.pool)
        .await
        {
            Ok(todos) => todos,
            Err(error) => {
                eprintln!("Failed to query reminders: {error}");
                continue;
            }
        };

        for todo in todos {
            if let Err(error) = app
                .notification()
                .builder()
                .title("Todo 提醒")
                .body(format!("{}: {}", todo.title, todo.content))
                .show()
            {
                eprintln!("Failed to show reminder for {}: {error}", todo.id);
                continue;
            }

            if let Err(error) =
                sqlx::query("UPDATE todos SET notified = 1 WHERE id = ? AND notified = 0")
                    .bind(todo.id)
                    .execute(&db_state.pool)
                    .await
            {
                eprintln!("Failed to mark reminder as notified: {error}");
            }
        }
    }
}
