//! Sixserver stat formulas, shared by the season and all-time columns. Legacy definition
//! (http/profile.php): games = W + D + L + DC, win% = W / games, DC% = DC / games * 100.
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
    pub disconnects: i64,
}

impl Tally {
    pub fn plus(self, o: Tally) -> Tally {
        Tally {
            won: self.won + o.won,
            drawn: self.drawn + o.drawn,
            lost: self.lost + o.lost,
            disconnects: self.disconnects + o.disconnects,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatLine {
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
    pub disconnects: i64,
    pub games: i64,
    pub win_percent: f64,
    pub dc_percent: f64,
}

/// Percentage with two decimals; zero games (or a corrupt negative count) yields 0.0.
pub fn percent(part: i64, total: i64) -> f64 {
    if total <= 0 || part <= 0 {
        return 0.0;
    }
    (part as f64 / total as f64 * 10_000.0).round() / 100.0
}

impl From<Tally> for StatLine {
    fn from(t: Tally) -> Self {
        let games = t.won + t.drawn + t.lost + t.disconnects;
        Self {
            won: t.won,
            drawn: t.drawn,
            lost: t.lost,
            disconnects: t.disconnects,
            games,
            win_percent: percent(t.won, games),
            dc_percent: percent(t.disconnects, games),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(won: i64, drawn: i64, lost: i64, disconnects: i64) -> Tally {
        Tally {
            won,
            drawn,
            lost,
            disconnects,
        }
    }

    #[test]
    fn games_include_disconnects() {
        let s = StatLine::from(tally(6, 2, 1, 1));
        assert_eq!(s.games, 10);
        assert_eq!(s.win_percent, 60.0);
        assert_eq!(s.dc_percent, 10.0);
    }

    #[test]
    fn zero_games_is_zero_not_nan() {
        let s = StatLine::from(Tally::default());
        assert_eq!((s.games, s.win_percent, s.dc_percent), (0, 0.0, 0.0));
        assert!(!percent(3, 0).is_nan());
        assert_eq!(percent(1, 0), 0.0);
    }

    #[test]
    fn rounds_to_two_decimals() {
        let s = StatLine::from(tally(11, 4, 6, 6));
        assert_eq!(s.games, 27);
        assert_eq!(s.win_percent, 40.74);
        assert_eq!(s.dc_percent, 22.22);
        assert_eq!(percent(1, 3), 33.33);
        assert_eq!(percent(2, 3), 66.67);
    }

    #[test]
    fn negative_counts_are_clamped() {
        assert_eq!(percent(-1, 10), 0.0);
        assert_eq!(percent(1, -10), 0.0);
    }

    #[test]
    fn plus_adds_every_field() {
        assert_eq!(
            tally(1, 2, 3, 4).plus(tally(10, 20, 30, 40)),
            tally(11, 22, 33, 44)
        );
    }

    #[test]
    fn serializes_camel_case() {
        let v = serde_json::to_value(StatLine::from(tally(1, 0, 0, 0))).unwrap();
        assert_eq!(v["winPercent"], 100.0);
        assert!(v.get("dcPercent").is_some());
    }
}
