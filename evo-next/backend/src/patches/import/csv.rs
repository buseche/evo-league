//! Teams-only CSV upload (header required, comma or semicolon separated, UTF-8 with optional
//! BOM). Players cannot be expressed here: they come from option files or JSON.
use super::validate::{checked_index, invalid, parse_kind};
use crate::error::AppError;
use crate::patches::option_file::{OptionFileData, ParsedTeam, TeamKind};

struct Record {
    line: usize,
    fields: Vec<String>,
}

/// The first line decides the delimiter: spreadsheets in some locales export `;`.
fn detect_delimiter(text: &str) -> char {
    let header = text.lines().next().unwrap_or("");
    let semis = header.matches(';').count();
    if semis > header.matches(',').count() {
        ';'
    } else {
        ','
    }
}

struct Splitter {
    delim: char,
    records: Vec<Record>,
    fields: Vec<String>,
    cur: String,
    quoted: bool,
    in_quotes: bool,
    line: usize,
    record_line: usize,
}

impl Splitter {
    fn new(delim: char) -> Self {
        Self {
            delim,
            records: Vec::new(),
            fields: Vec::new(),
            cur: String::new(),
            quoted: false,
            in_quotes: false,
            line: 1,
            record_line: 1,
        }
    }

    fn end_field(&mut self) {
        let field = std::mem::take(&mut self.cur);
        self.fields.push(field.trim().to_string());
        self.quoted = false;
    }

    fn end_record(&mut self) {
        self.end_field();
        let fields = std::mem::take(&mut self.fields);
        if fields.iter().any(|f| !f.is_empty()) {
            self.records.push(Record {
                line: self.record_line,
                fields,
            });
        }
        self.record_line = self.line;
    }

    fn feed(&mut self, c: char, next: Option<char>) -> bool {
        if self.in_quotes {
            return self.feed_quoted(c, next);
        }
        match c {
            '"' if self.cur.is_empty() && !self.quoted => {
                self.in_quotes = true;
                self.quoted = true;
            }
            '\n' => {
                self.line += 1;
                self.end_record();
            }
            '\r' => {}
            c if c == self.delim => self.end_field(),
            c => self.cur.push(c),
        }
        false
    }

    /// Returns true when `next` was consumed (an escaped quote).
    fn feed_quoted(&mut self, c: char, next: Option<char>) -> bool {
        match (c, next) {
            ('"', Some('"')) => {
                self.cur.push('"');
                return true;
            }
            ('"', _) => self.in_quotes = false,
            ('\n', _) => {
                self.line += 1;
                self.cur.push(c);
            }
            _ => self.cur.push(c),
        }
        false
    }

    fn finish(mut self) -> Result<Vec<Record>, AppError> {
        if self.in_quotes {
            return Err(invalid(format!(
                "line {}: unterminated quoted field",
                self.record_line
            )));
        }
        if !self.cur.is_empty() || !self.fields.is_empty() {
            self.end_record();
        }
        Ok(self.records)
    }
}

fn split_records(text: &str) -> Result<Vec<Record>, AppError> {
    let mut s = Splitter::new(detect_delimiter(text));
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if s.feed(c, chars.peek().copied()) {
            chars.next();
        }
    }
    s.finish()
}

struct Columns {
    index: usize,
    name: usize,
    abbr: Option<usize>,
    kind: Option<usize>,
    width: usize,
}

fn find(header: &[String], names: &[&str]) -> Option<usize> {
    header
        .iter()
        .position(|h| names.contains(&h.to_ascii_lowercase().as_str()))
}

fn read_header(header: &[String]) -> Result<Columns, AppError> {
    if find(header, &["player_index"]).is_some() {
        return Err(invalid(
            "CSV upload supports teams only; import players from an option file or JSON",
        ));
    }
    let required = |names: &[&str]| {
        find(header, names).ok_or_else(|| invalid("CSV header must contain team_index and name"))
    };
    Ok(Columns {
        index: required(&["team_index"])?,
        name: required(&["name"])?,
        abbr: find(header, &["abbreviation", "abbr"]),
        kind: find(header, &["kind"]),
        width: header.len(),
    })
}

fn cell(rec: &Record, at: Option<usize>) -> &str {
    at.and_then(|i| rec.fields.get(i))
        .map_or("", String::as_str)
}

fn read_team(rec: &Record, cols: &Columns) -> Result<ParsedTeam, AppError> {
    let line = rec.line;
    if rec.fields.iter().skip(cols.width).any(|f| !f.is_empty()) {
        return Err(invalid(format!(
            "line {line}: more fields than the header declares"
        )));
    }
    let index = cell(rec, Some(cols.index))
        .parse::<i64>()
        .ok()
        .and_then(checked_index)
        .ok_or_else(|| {
            invalid(format!(
                "line {line}: team_index must be an integer from 0 to 2147483647"
            ))
        })?;
    let kind = match cell(rec, cols.kind) {
        "" => TeamKind::Club,
        raw => parse_kind(raw)
            .ok_or_else(|| invalid(format!("line {line}: kind must be club or national")))?,
    };
    Ok(ParsedTeam {
        index,
        name: cell(rec, Some(cols.name)).to_string(),
        abbr: cell(rec, cols.abbr).to_string(),
        kind,
    })
}

pub fn parse_teams_csv(bytes: &[u8]) -> Result<OptionFileData, AppError> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("CSV must be UTF-8 encoded"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut records = split_records(text)?.into_iter();
    let header = records.next().ok_or_else(|| invalid("CSV is empty"))?;
    let cols = read_header(&header.fields)?;
    let teams = records
        .map(|r| read_team(&r, &cols))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(OptionFileData {
        teams,
        players: Vec::new(),
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<OptionFileData, AppError> {
        parse_teams_csv(text.as_bytes())
    }

    fn msg(text: &str) -> String {
        match parse(text) {
            Err(AppError::Unprocessable(m)) => m,
            other => panic!("expected 422, got {other:?}"),
        }
    }

    #[test]
    fn comma_with_crlf_and_default_kind() {
        let d = parse("team_index,name,abbreviation,kind\r\n1,Boca,BOC,club\r\n2,Chile,CHI,national\r\n3,River,,\r\n").unwrap();
        assert_eq!(d.teams.len(), 3);
        assert_eq!(d.teams[1].kind, TeamKind::National);
        assert_eq!(d.teams[2].kind, TeamKind::Club);
        assert_eq!(d.teams[2].abbr, "");
    }

    #[test]
    fn semicolon_bom_and_optional_columns() {
        let d = parse("\u{feff}team_index;name\n7;Peñarol\n").unwrap();
        assert_eq!((d.teams[0].index, d.teams[0].name.as_str()), (7, "Peñarol"));
    }

    #[test]
    fn quotes_escape_delimiters_quotes_and_newlines() {
        let d =
            parse("team_index,name,abbr\n1,\"Club, \"\"The\"\" Best\",CB\n2,\"Two\nLines\",TL\n")
                .unwrap();
        assert_eq!(d.teams[0].name, "Club, \"The\" Best");
        assert_eq!(d.teams[1].name, "Two\nLines");
    }

    #[test]
    fn trailing_commas_blank_lines_and_missing_final_newline() {
        let d = parse("team_index,name,\n\n1,A,\n   \n2,B,").unwrap();
        assert_eq!(d.teams.len(), 2);
    }

    #[test]
    fn errors_name_the_line() {
        assert!(msg("team_index,name,kind\n1,A,club\n2,B,classic\n").starts_with("line 3:"));
        assert!(msg("team_index,name\nx,A\n").starts_with("line 2:"));
        assert!(msg("team_index,name\n1,A,extra\n").starts_with("line 2:"));
        assert!(msg("team_index,name\n1,\"open\n").starts_with("line 2:"));
    }

    #[test]
    fn header_rules() {
        assert!(msg("").contains("empty"));
        assert!(msg("name,abbr\nA,B\n").contains("team_index"));
        assert!(msg("team_index,player_index,name\n1,2,A\n").contains("teams only"));
        assert!(matches!(
            parse_teams_csv(&[0xFF, 0xFE]),
            Err(AppError::Unprocessable(_))
        ));
    }
}
