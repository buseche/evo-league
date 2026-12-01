use serde::Serialize;

use super::repo::StatsRow;

const DEFAULT_SEASON: i64 = 1;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    pub online_users: i64,
    pub maintenance: bool,
    pub season: i64,
}

impl From<StatsRow> for StatusView {
    fn from(r: StatsRow) -> Self {
        Self {
            // A stale or corrupt negative counter must never reach the UI.
            online_users: r.online_users.max(0),
            maintenance: r.maintenance != 0,
            season: r.season,
        }
    }
}

impl StatusView {
    /// Fresh installs may have no row yet; report an idle server instead of failing.
    pub fn empty() -> Self {
        Self {
            online_users: 0,
            maintenance: false,
            season: DEFAULT_SEASON,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(online_users: i64, maintenance: i64, season: i64) -> StatsRow {
        StatsRow {
            online_users,
            maintenance,
            season,
        }
    }

    #[test]
    fn maps_tinyint_to_bool() {
        assert!(!StatusView::from(row(3, 0, 2)).maintenance);
        assert!(StatusView::from(row(3, 1, 2)).maintenance);
    }

    #[test]
    fn clamps_negative_online_users() {
        assert_eq!(StatusView::from(row(-5, 0, 1)).online_users, 0);
        assert_eq!(StatusView::from(row(42, 0, 1)).online_users, 42);
    }

    #[test]
    fn empty_defaults_to_idle_season_one() {
        assert_eq!(
            StatusView::empty(),
            StatusView {
                online_users: 0,
                maintenance: false,
                season: 1
            }
        );
    }

    #[test]
    fn serializes_camel_case() {
        let v = serde_json::to_value(StatusView::from(row(7, 1, 3))).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"onlineUsers": 7, "maintenance": true, "season": 3})
        );
    }
}
