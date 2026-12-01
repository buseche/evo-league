//! Fixed-stride readers over the deciphered buffer. Every slice access is
//! bounds-checked so a malformed file can only yield missing entries.

use super::layout::*;
use super::{ParsedPlayer, ParsedTeam, TeamKind};
use crate::patches::option_file::nations::NATIONAL_NAMES;

fn field(data: &[u8], at: usize, len: usize) -> &[u8] {
    data.get(at..at + len).unwrap_or(&[])
}

fn c_string(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

fn utf16_string(raw: &[u8]) -> String {
    let units = raw
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0);
    char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Abbreviations are single-byte; non-ASCII bytes (e.g. 0xD1) are read as Latin-1.
fn latin1_string(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    raw[..end]
        .iter()
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn read_clubs(data: &[u8]) -> Vec<ParsedTeam> {
    (0..CLUB_COUNT)
        .filter_map(|club| {
            let at = CLUB_TABLE + club * CLUB_RECORD;
            let raw_name = field(data, at, CLUB_NAME_FIELD);
            if raw_name.first().is_none_or(|&b| b == 0) {
                return None;
            }
            let abbr = field(data, at + CLUB_ABBR_OFFSET, CLUB_ABBR_LEN);
            Some(ParsedTeam {
                index: CLUB_TEAM_BASE + club as u32,
                name: c_string(raw_name),
                abbr: latin1_string(abbr),
                kind: TeamKind::Club,
            })
        })
        .collect()
}

pub fn national_teams() -> Vec<ParsedTeam> {
    NATIONAL_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| ParsedTeam {
            index: index as u32,
            name: (*name).to_string(),
            abbr: String::new(),
            kind: TeamKind::National,
        })
        .collect()
}

/// Squad membership as (team index, player index) pairs; slot 0 means empty.
fn squad_members(data: &[u8], base: usize, slots: usize, team: u32) -> Vec<(u32, u32)> {
    field(data, base, slots * 2)
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]) as u32)
        .filter(|&player| player != 0)
        .map(|player| (team, player))
        .collect()
}

/// First club squad wins over national squads for a player in several squads.
pub fn assign_teams(data: &[u8]) -> std::collections::HashMap<u32, u32> {
    let mut map = std::collections::HashMap::new();
    for club in 0..CLUB_COUNT {
        let base = CLUB_SQUADS + club * CLUB_SLOTS * 2;
        for (team, player) in squad_members(data, base, CLUB_SLOTS, CLUB_TEAM_BASE + club as u32) {
            map.entry(player).or_insert(team);
        }
    }
    for nation in 0..NATIONAL_NAMES.len() {
        let base = NATIONAL_SQUADS + nation * NATIONAL_SLOTS * 2;
        for (team, player) in squad_members(data, base, NATIONAL_SLOTS, nation as u32) {
            map.entry(player).or_insert(team);
        }
    }
    map
}

fn read_player(data: &[u8], record: usize, index: u32) -> Option<ParsedPlayer> {
    let name = utf16_string(field(data, record, PLAYER_NAME_FIELD));
    if name.is_empty() {
        return None;
    }
    let shirt = field(data, record + PLAYER_SHIRT_OFFSET, PLAYER_SHIRT_LEN);
    Some(ParsedPlayer {
        index,
        name,
        shirt_name: c_string(shirt),
        team_index: None,
    })
}

pub fn read_players(data: &[u8]) -> Vec<ParsedPlayer> {
    let standard = (1..PLAYER_COUNT as u32)
        .filter_map(|i| read_player(data, PLAYER_TABLE + i as usize * PLAYER_RECORD, i));
    let edited = (0..EDITED_PLAYER_COUNT as u32).filter_map(|n| {
        let record = EDITED_PLAYER_TABLE + n as usize * PLAYER_RECORD;
        read_player(data, record, EDITED_PLAYER_BASE + n)
    });
    standard.chain(edited).collect()
}
