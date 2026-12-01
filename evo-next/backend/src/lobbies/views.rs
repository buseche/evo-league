//! Wire shapes (camelCase) for the lobby endpoints, plus the pure pending-diff.
use serde::Serialize;

use super::repo::{ActiveRow, LobbyRow};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LobbyView {
    pub id: i64,
    pub position: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub lobby_type: String,
    pub show_matches: bool,
    pub check_roster_hash: bool,
}

impl From<LobbyRow> for LobbyView {
    fn from(r: LobbyRow) -> Self {
        Self {
            id: r.id,
            position: r.position,
            name: r.name,
            lobby_type: r.lobby_type,
            show_matches: r.show_matches != 0,
            check_roster_hash: r.check_roster_hash != 0,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningView {
    pub position: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub lobby_type: String,
    pub show_matches: bool,
    pub check_roster_hash: bool,
    pub source: String,
}

impl From<&ActiveRow> for RunningView {
    fn from(r: &ActiveRow) -> Self {
        Self {
            position: r.position,
            name: r.name.clone(),
            lobby_type: r.lobby_type.clone(),
            show_matches: r.show_matches != 0,
            check_roster_hash: r.check_roster_hash != 0,
            source: r.source.clone(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LobbiesView {
    pub lobbies: Vec<LobbyView>,
    pub running: Vec<RunningView>,
    pub pending: bool,
    pub running_started_at: Option<String>,
    pub restart_configured: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestartView {
    pub accepted: bool,
    pub online_users: i64,
}

/// An empty configured list means Sixserver runs the yaml, so there is nothing pending.
/// Otherwise the ordered (name, type, flags) tuples must match what is running.
pub fn is_pending(configured: &[LobbyRow], running: &[ActiveRow]) -> bool {
    if configured.is_empty() {
        return false;
    }
    let key_c = |r: &LobbyRow| {
        (
            r.name.clone(),
            r.lobby_type.clone(),
            r.show_matches != 0,
            r.check_roster_hash != 0,
        )
    };
    let key_r = |r: &ActiveRow| {
        (
            r.name.clone(),
            r.lobby_type.clone(),
            r.show_matches != 0,
            r.check_roster_hash != 0,
        )
    };
    let c: Vec<_> = configured.iter().map(key_c).collect();
    let r: Vec<_> = running.iter().map(key_r).collect();
    c != r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(name: &str, ty: &str, sm: i64, ch: i64) -> LobbyRow {
        LobbyRow {
            id: 1,
            position: 0,
            name: name.into(),
            lobby_type: ty.into(),
            show_matches: sm,
            check_roster_hash: ch,
        }
    }

    fn run(name: &str, ty: &str, sm: i64, ch: i64) -> ActiveRow {
        ActiveRow {
            position: 0,
            name: name.into(),
            lobby_type: ty.into(),
            show_matches: sm,
            check_roster_hash: ch,
            source: "db".into(),
            started_at: "2026-01-01T00:00:00Z".into(),
        }
    }

    #[test]
    fn empty_config_is_never_pending() {
        assert!(!is_pending(&[], &[]));
        assert!(!is_pending(&[], &[run("a", "open", 1, 1)]));
    }

    #[test]
    fn identical_lists_are_not_pending() {
        let c = [cfg("a", "open", 1, 1), cfg("b", "A", 0, 1)];
        let r = [run("a", "open", 1, 1), run("b", "A", 0, 1)];
        assert!(!is_pending(&c, &r));
    }

    #[test]
    fn any_difference_is_pending() {
        let c = [cfg("a", "open", 1, 1)];
        assert!(is_pending(&c, &[]));
        assert!(is_pending(&c, &[run("b", "open", 1, 1)]));
        assert!(is_pending(&c, &[run("a", "noStats", 1, 1)]));
        assert!(is_pending(&c, &[run("a", "open", 0, 1)]));
        assert!(is_pending(&c, &[run("a", "open", 1, 0)]));
        assert!(is_pending(
            &c,
            &[run("a", "open", 1, 1), run("b", "open", 1, 1)]
        ));
        let c2 = [cfg("a", "open", 1, 1), cfg("b", "open", 1, 1)];
        let swapped = [run("b", "open", 1, 1), run("a", "open", 1, 1)];
        assert!(is_pending(&c2, &swapped));
    }

    #[test]
    fn serializes_type_key_and_camel_case() {
        let v = serde_json::to_value(LobbyView::from(cfg("a", "A,3B", 1, 0))).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"id":1,"position":0,"name":"a","type":"A,3B",
                "showMatches":true,"checkRosterHash":false})
        );
    }
}
