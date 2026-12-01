//! Minimal ISO-8601 parsing so the crate needs no date library: the only consumer is the
//! tournament `startsAt` field, which is stored as a UTC DATETIME via epoch seconds.

/// Days since 1970-01-01 for a proleptic Gregorian date (Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn num(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Splits `rest` into (clock, offset-seconds). No offset means UTC.
fn split_offset(rest: &str) -> Option<(&str, i64)> {
    if let Some(clock) = rest.strip_suffix(['Z', 'z']) {
        return Some((clock, 0));
    }
    let Some(pos) = rest.rfind(['+', '-']) else {
        return Some((rest, 0));
    };
    let (clock, off) = rest.split_at(pos);
    let sign = if off.starts_with('-') { -1 } else { 1 };
    let digits: String = off[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 {
        return None;
    }
    let (h, m) = (num(&digits[..2])?, num(&digits[2..])?);
    if h > 23 || m > 59 {
        return None;
    }
    Some((clock, sign * (h * 3600 + m * 60)))
}

fn parse_clock(clock: &str) -> Option<i64> {
    let main = clock.split('.').next()?;
    if let Some(frac) = clock.split_once('.').map(|p| p.1) {
        num(frac)?;
    }
    let parts: Vec<&str> = main.split(':').collect();
    let (h, m, s) = match parts.as_slice() {
        [h, m] => (num(h)?, num(m)?, 0),
        [h, m, s] => (num(h)?, num(m)?, num(s)?),
        _ => return None,
    };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

/// Parses `YYYY-MM-DDTHH:MM[:SS[.fff]][Z|+HH:MM]` into UTC epoch seconds.
pub fn parse_iso_epoch(input: &str) -> Option<i64> {
    let (date, rest) = input.trim().split_once(['T', 't'])?;
    let d: Vec<&str> = date.split('-').collect();
    let [y, m, day] = d.as_slice() else {
        return None;
    };
    if y.len() != 4 || m.len() != 2 || day.len() != 2 {
        return None;
    }
    let (y, m, day) = (num(y)?, num(m)?, num(day)?);
    if !(1..=12).contains(&m) || day < 1 || day > days_in_month(y, m) {
        return None;
    }
    let (clock, offset) = split_offset(rest)?;
    let secs = parse_clock(clock)?;
    Some(days_from_civil(y, m, day) * 86_400 + secs - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utc_and_offsets() {
        assert_eq!(parse_iso_epoch("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso_epoch("2026-12-01T10:00:00Z"), Some(1_796_119_200));
        assert_eq!(parse_iso_epoch("2026-12-01T10:00"), Some(1_796_119_200));
        assert_eq!(
            parse_iso_epoch("2026-12-01T12:00:00+02:00"),
            Some(1_796_119_200)
        );
        assert_eq!(
            parse_iso_epoch("2026-12-01T05:30:00-0430"),
            Some(1_796_119_200)
        );
        assert_eq!(
            parse_iso_epoch("2026-12-01T10:00:00.123Z"),
            Some(1_796_119_200)
        );
    }

    #[test]
    fn handles_leap_days_and_pre_epoch() {
        assert!(parse_iso_epoch("2024-02-29T00:00:00Z").is_some());
        assert_eq!(parse_iso_epoch("2023-02-29T00:00:00Z"), None);
        assert_eq!(parse_iso_epoch("1969-12-31T23:59:59Z"), Some(-1));
    }

    #[test]
    fn rejects_garbage() {
        for bad in [
            "",
            "2026-12-01",
            "tomorrow",
            "2026-13-01T00:00Z",
            "2026-12-01T25:00Z",
            "2026-12-01T10:00:00+99:00",
            "2026-12-01T10:xx",
            "26-12-01T10:00Z",
        ] {
            assert_eq!(parse_iso_epoch(bad), None, "{bad}");
        }
    }
}
