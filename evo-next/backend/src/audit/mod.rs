//! Append-only audit trail (evo_audit_log). `record` takes any executor so callers can write the
//! entry inside the same transaction as the change it describes.
mod routes;

use sqlx::{Executor, MySql};

pub use routes::router;

const MAX_DETAILS_CHARS: usize = 500;

/// Details are free text from the caller: never pass secrets. They are cut to the column width.
pub fn truncate_details(details: &str) -> String {
    details.chars().take(MAX_DETAILS_CHARS).collect()
}

pub async fn record<'e, E>(
    executor: E,
    actor_id: Option<i32>,
    action: &str,
    target_player_id: Option<i32>,
    details: Option<&str>,
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = MySql>,
{
    sqlx::query(
        "INSERT INTO evo_audit_log (actor_id, action, target_player_id, details, created_at) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP())",
    )
    .bind(actor_id)
    .bind(action)
    .bind(target_player_id)
    .bind(details.map(truncate_details))
    .execute(executor)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_are_cut_to_the_column_width_on_char_boundaries() {
        let long = "ñ".repeat(900);
        let cut = truncate_details(&long);
        assert_eq!(cut.chars().count(), 500);
        assert_eq!(truncate_details("short"), "short");
    }
}
