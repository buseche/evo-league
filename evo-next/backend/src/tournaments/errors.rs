use super::engine::EngineError;
use crate::error::AppError;

/// Engine rule violations map to client errors; a locked winner is a state conflict.
pub fn engine_error(e: EngineError) -> AppError {
    match e {
        EngineError::WinnerLocked { .. } => AppError::Conflict(
            "the winner cannot change because the next match is already decided".into(),
        ),
        other => AppError::Unprocessable(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_winner_is_conflict_others_unprocessable() {
        assert!(matches!(
            engine_error(EngineError::WinnerLocked { round: 1, slot: 1 }),
            AppError::Conflict(_)
        ));
        assert!(matches!(
            engine_error(EngineError::MatchNotReady { round: 1, slot: 1 }),
            AppError::Unprocessable(_)
        ));
    }
}
