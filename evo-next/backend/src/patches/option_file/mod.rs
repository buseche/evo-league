//! Read-only parser for the PES6 PC option file (`KONAMI-WIN32PES6OPT`).
//!
//! The input is untrusted: size and per-block checksums are verified before any
//! table is read, and no code path panics on malformed data.

mod decrypt;
mod error;
mod keys;
mod layout;
mod nations;
mod tables;

#[doc(hidden)]
pub mod test_support;

#[cfg(test)]
mod tests;

pub use error::OptionFileError;
pub use layout::CLUB_TEAM_BASE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamKind {
    Club,
    National,
}

/// `index` of a club is `CLUB_TEAM_BASE + club slot`, the game's squad team
/// number. UNVERIFIED assumption: it equals the team id the game sends to
/// Sixserver. National teams use 0..=63 (57 nations, then 7 classic squads).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTeam {
    pub index: u32,
    pub name: String,
    pub abbr: String,
    pub kind: TeamKind,
}

/// `index` is the game's player id; edited players are 32768 + slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPlayer {
    pub index: u32,
    pub name: String,
    pub shirt_name: String,
    pub team_index: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OptionFileData {
    pub teams: Vec<ParsedTeam>,
    pub players: Vec<ParsedPlayer>,
    pub warnings: Vec<String>,
}

pub fn parse_option_file(bytes: &[u8]) -> Result<OptionFileData, OptionFileError> {
    let data = decrypt::open_container(bytes)?;
    let mut teams = tables::national_teams();
    teams.extend(tables::read_clubs(&data));
    let squads = tables::assign_teams(&data);
    let mut players = tables::read_players(&data);
    for player in &mut players {
        player.team_index = squads.get(&player.index).copied();
    }
    Ok(OptionFileData {
        teams,
        players,
        warnings: Vec::new(),
    })
}
