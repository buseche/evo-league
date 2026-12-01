//! Response shapes plus the pure rules that turn raw legacy columns into API values.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Active,
    Banned,
    Rejected,
}

/// The single status definition for actions and views (the SQL CASE in `repo` mirrors it for
/// filters and counts): an active ban wins over rejection, which wins over pending.
pub fn derive_status(has_live_ban: bool, rejected: bool, approved: Option<&str>) -> Status {
    if has_live_ban {
        Status::Banned
    } else if rejected {
        Status::Rejected
    } else if approved != Some("yes") {
        Status::Pending
    } else {
        Status::Active
    }
}

/// Legacy rows store 'n/a' (or nothing) when the member gave no email.
pub fn clean_mail(raw: Option<String>) -> Option<String> {
    let mail = raw?.trim().to_string();
    (!mail.is_empty() && !mail.eq_ignore_ascii_case("n/a")).then_some(mail)
}

pub fn non_empty(raw: String) -> Option<String> {
    let v = raw.trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// Epoch seconds to `YYYY-MM-DDTHH:MM:SSZ` (Hinnant's civil-from-days).
pub fn epoch_to_iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// 0 means permanent in the legacy table; a missing/zero join date is unknown.
pub fn optional_iso(secs: i64) -> Option<String> {
    (secs > 0).then(|| epoch_to_iso(secs))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanView {
    pub id: i64,
    pub reason: String,
    pub expires_at: Option<String>,
    pub forum_link: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub id: i64,
    pub name: String,
    pub mail: Option<String>,
    pub join_date: Option<String>,
    pub status: Status,
    pub reject_reason: Option<String>,
    pub active_ban: Option<BanView>,
    pub roles: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberPage {
    pub items: Vec<MemberView>,
    pub next_cursor: Option<i64>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct CountsView {
    pub pending: i64,
    pub active: i64,
    pub banned: i64,
    pub rejected: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub active: bool,
    pub reason: String,
    pub forum_link: Option<String>,
    pub created_at: String,
    pub expires_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_precedence_ban_then_rejected_then_pending() {
        use Status::*;
        assert_eq!(derive_status(true, true, Some("yes")), Banned);
        assert_eq!(derive_status(false, true, Some("yes")), Rejected);
        assert_eq!(derive_status(false, true, Some("no")), Rejected);
        assert_eq!(derive_status(false, false, Some("no")), Pending);
        assert_eq!(derive_status(false, false, None), Pending);
        assert_eq!(derive_status(false, false, Some("YES")), Pending);
        assert_eq!(derive_status(false, false, Some("yes")), Active);
    }

    #[test]
    fn mail_placeholder_is_null() {
        assert_eq!(clean_mail(None), None);
        assert_eq!(clean_mail(Some("n/a".into())), None);
        assert_eq!(clean_mail(Some(" N/A ".into())), None);
        assert_eq!(clean_mail(Some("".into())), None);
        assert_eq!(clean_mail(Some("a@b.c".into())), Some("a@b.c".into()));
    }

    #[test]
    fn iso_conversion_matches_known_instants() {
        assert_eq!(epoch_to_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(epoch_to_iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(epoch_to_iso(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(epoch_to_iso(4_102_444_799), "2099-12-31T23:59:59Z");
        assert_eq!(epoch_to_iso(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn zero_epoch_is_absent() {
        assert_eq!(optional_iso(0), None);
        assert_eq!(optional_iso(-5), None);
        assert_eq!(
            optional_iso(86_400).as_deref(),
            Some("1970-01-02T00:00:00Z")
        );
    }

    #[test]
    fn blank_strings_are_absent() {
        assert_eq!(non_empty("  ".into()), None);
        assert_eq!(non_empty(" x ".into()).as_deref(), Some("x"));
    }
}
