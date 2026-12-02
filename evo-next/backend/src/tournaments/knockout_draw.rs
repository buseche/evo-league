//! Draw of a pure knockout (no group stage): the draw orders the entries into seeds and builds
//! the bracket in the caller's transaction, so the tournament goes from draft straight to knockout.
use sqlx::MySqlConnection;

use super::advance_service::{insert_knockout, KnockoutLegs};
use super::engine::{build_seeded_knockout, order_entries, DrawMode, FinalPhase};
use super::errors::engine_error;
use super::repo;
use super::rows::{EntryRow, Status, TournamentRow};
use crate::error::AppError;

pub const MIN_ENTRIES: usize = 2;
pub const MAX_ENTRIES: usize = 64;
const MIN_THIRD_PLACE_ENTRIES: usize = 4;

pub(super) async fn draw(
    conn: &mut MySqlConnection,
    t: &TournamentRow,
    entries: &[EntryRow],
    mode: DrawMode,
    rng_seed: u64,
) -> Result<(), AppError> {
    let FinalPhase::Knockout {
        knockout_legs,
        final_legs,
        third_place,
    } = t.final_phase()?
    else {
        return Err(AppError::Internal(
            "knockout-only tournament lost its format".into(),
        ));
    };
    check_entry_count(entries.len(), third_place)?;
    let ids: Vec<i64> = entries.iter().map(|e| e.id).collect();
    let seeds = order_entries(&ids, mode, rng_seed).map_err(engine_error)?;
    let bracket = build_seeded_knockout(&seeds).map_err(engine_error)?;
    for (i, entry) in seeds.iter().enumerate() {
        repo::set_seed(conn, *entry, i as i64 + 1).await?;
    }
    let legs = KnockoutLegs {
        rounds: knockout_legs,
        final_round: final_legs,
    };
    insert_knockout(conn, t.id, &bracket, legs, third_place).await?;
    repo::set_status(conn, t.id, Status::Knockout.as_str()).await?;
    Ok(())
}

fn check_entry_count(count: usize, third_place: bool) -> Result<(), AppError> {
    if count < MIN_ENTRIES {
        return Err(AppError::Unprocessable(format!(
            "a knockout needs at least {MIN_ENTRIES} players"
        )));
    }
    if count > MAX_ENTRIES {
        return Err(AppError::Unprocessable(format!(
            "a knockout allows at most {MAX_ENTRIES} players"
        )));
    }
    if third_place && count < MIN_THIRD_PLACE_ENTRIES {
        return Err(AppError::Unprocessable(format!(
            "a third-place match needs at least {MIN_THIRD_PLACE_ENTRIES} players"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_count_limits() {
        assert!(check_entry_count(1, false).is_err());
        assert!(check_entry_count(2, false).is_ok());
        assert!(check_entry_count(3, true).is_err());
        assert!(check_entry_count(4, true).is_ok());
        assert!(check_entry_count(64, false).is_ok());
        assert!(check_entry_count(65, false).is_err());
    }
}
