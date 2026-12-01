//! Cross-checks between a tournament and its patch's teams. Both helpers take the patch row's
//! shared lock, so a concurrent patch replace or delete waits for the writer's transaction.
use sqlx::MySqlConnection;

use super::entries_input::EntryInput;
use crate::error::AppError;
use crate::patches::repo as patch_repo;

/// 422 unless the patch exists; locks it so it cannot be deleted before the insert commits.
pub async fn ensure_patch(conn: &mut MySqlConnection, patch_id: i64) -> Result<(), AppError> {
    if patch_repo::lock_shared(conn, patch_id).await? {
        Ok(())
    } else {
        Err(AppError::Unprocessable("patch does not exist".into()))
    }
}

/// Teams may only be assigned in a tournament with a patch, and must belong to that patch.
pub async fn validate_teams(
    conn: &mut MySqlConnection,
    patch_id: Option<i64>,
    inputs: &[EntryInput],
) -> Result<(), AppError> {
    let wanted: Vec<i32> = inputs.iter().filter_map(|e| e.team_index).collect();
    if wanted.is_empty() {
        return Ok(());
    }
    let Some(patch_id) = patch_id else {
        return Err(AppError::Unprocessable(
            "the tournament has no patch, so teams cannot be assigned".into(),
        ));
    };
    ensure_patch(conn, patch_id).await?;
    let found = patch_repo::existing_team_indexes(conn, patch_id, &wanted).await?;
    match wanted.iter().find(|w| !found.contains(&i64::from(**w))) {
        Some(missing) => Err(AppError::Unprocessable(format!(
            "team {missing} does not exist in the tournament's patch"
        ))),
        None => Ok(()),
    }
}
