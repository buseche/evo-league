//! Upload parsing. Every format yields the same `OptionFileData`, which then goes through the
//! shared validation, so the database layer never sees unchecked input.
mod csv;
mod json;
mod validate;

use crate::error::AppError;
use crate::patches::option_file::{parse_option_file, OptionFileData, OptionFileError, TeamKind};

pub use validate::{validate, validate_team_text, MAX_PLAYERS, MAX_TEAMS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    OptionFile,
    Csv,
    Json,
}

impl ImportFormat {
    pub fn parse(raw: Option<&str>) -> Result<Self, AppError> {
        match raw {
            Some("of") => Ok(Self::OptionFile),
            Some("csv") => Ok(Self::Csv),
            Some("json") => Ok(Self::Json),
            _ => Err(validate::invalid("format must be of, csv or json")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OptionFile => "of",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

/// Option files carry no national team names; the parser fills the game's original slot names.
const NATIONAL_NAMES_WARNING: &str = "Los nombres de selecciones provienen de los slots originales del juego; los parches suelen reutilizarlos, revisa y renombra los que no coincidan.";

fn option_file_error(e: OptionFileError) -> AppError {
    match e {
        OptionFileError::WrongSize { expected, actual } => validate::invalid(format!(
            "not a PES6 option file: expected {expected} bytes, got {actual}"
        )),
        OptionFileError::ChecksumMismatch { block, .. } => validate::invalid(format!(
            "option file is corrupted or not a PES6 PC option file (checksum mismatch in block {block})"
        )),
    }
}

/// CPU-bound and synchronous: callers run it on a blocking thread.
pub fn parse_upload(format: ImportFormat, bytes: &[u8]) -> Result<OptionFileData, AppError> {
    let data = match format {
        ImportFormat::OptionFile => {
            let mut data = parse_option_file(bytes).map_err(option_file_error)?;
            validate::clear_unknown_player_teams(&mut data);
            if data.teams.iter().any(|t| t.kind == TeamKind::National) {
                data.warnings.push(NATIONAL_NAMES_WARNING.to_string());
            }
            data
        }
        ImportFormat::Csv => csv::parse_teams_csv(bytes)?,
        ImportFormat::Json => json::parse_json(bytes)?,
    };
    validate(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_parsing() {
        assert_eq!(
            ImportFormat::parse(Some("of")).unwrap(),
            ImportFormat::OptionFile
        );
        assert_eq!(ImportFormat::parse(Some("json")).unwrap().as_str(), "json");
        assert!(ImportFormat::parse(Some("xml")).is_err());
        assert!(ImportFormat::parse(None).is_err());
    }

    #[test]
    fn option_file_errors_are_client_errors_without_internals() {
        match parse_upload(ImportFormat::OptionFile, b"short") {
            Err(AppError::Unprocessable(m)) => assert!(m.contains("expected")),
            other => panic!("expected 422, got {other:?}"),
        }
    }
}
