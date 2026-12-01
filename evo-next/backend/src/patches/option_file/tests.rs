use super::decrypt::{self, apply_pc_mask, block_checksum, encipher_blocks};
use super::layout::*;
use super::*;

/// Builds a valid encrypted file from a plain buffer (inverse of the parser's decrypt).
fn seal(mut plain: Vec<u8>) -> Vec<u8> {
    encipher_blocks(&mut plain);
    for (block, start) in BLOCK_START.iter().enumerate() {
        let sum = block_checksum(&plain, block);
        let at = start - 8;
        plain[at..at + 4].copy_from_slice(&sum.to_le_bytes());
    }
    apply_pc_mask(&mut plain);
    plain
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect()
}

fn set(plain: &mut [u8], at: usize, bytes: &[u8]) {
    plain[at..at + bytes.len()].copy_from_slice(bytes);
}

fn set_club(plain: &mut [u8], club: usize, name: &str, abbr: &str) {
    let at = CLUB_TABLE + club * CLUB_RECORD;
    set(plain, at, name.as_bytes());
    set(plain, at + CLUB_ABBR_OFFSET, abbr.as_bytes());
}

fn set_player(plain: &mut [u8], record: usize, name: &str, shirt: &str) {
    set(plain, record, &utf16(name));
    set(plain, record + PLAYER_SHIRT_OFFSET, shirt.as_bytes());
}

fn set_squad(plain: &mut [u8], base: usize, players: &[u16]) {
    for (slot, player) in players.iter().enumerate() {
        set(plain, base + slot * 2, &player.to_le_bytes());
    }
}

fn synthetic() -> Vec<u8> {
    let mut plain = vec![0u8; FILE_LENGTH];
    set_club(&mut plain, 0, "Boca Juniors", "BOC");
    set_club(&mut plain, 2, "Peñarol", "PEN");
    set_player(
        &mut plain,
        PLAYER_TABLE + PLAYER_RECORD,
        "R. Riquelme",
        "RIQUELME",
    );
    set_player(
        &mut plain,
        PLAYER_TABLE + 2 * PLAYER_RECORD,
        "L. Suarez",
        "SUAREZ",
    );
    set_player(&mut plain, EDITED_PLAYER_TABLE, "Edited One", "EDIT");
    set_squad(&mut plain, CLUB_SQUADS, &[1]);
    set_squad(&mut plain, CLUB_SQUADS + 2 * CLUB_SLOTS * 2, &[2, 0, 1]);
    set_squad(
        &mut plain,
        NATIONAL_SQUADS + 5 * NATIONAL_SLOTS * 2,
        &[2, 32768],
    );
    seal(plain)
}

#[test]
fn roundtrip_parses_teams_players_and_squads() {
    let data = parse_option_file(&synthetic()).unwrap();
    let clubs: Vec<_> = data
        .teams
        .iter()
        .filter(|t| t.kind == TeamKind::Club)
        .collect();
    assert_eq!(clubs.len(), 2);
    assert_eq!(
        (
            clubs[0].index,
            clubs[0].name.as_str(),
            clubs[0].abbr.as_str()
        ),
        (73, "Boca Juniors", "BOC")
    );
    assert_eq!((clubs[1].index, clubs[1].name.as_str()), (75, "Peñarol"));
    let by_index = |i: u32| data.players.iter().find(|p| p.index == i).unwrap();
    assert_eq!(by_index(1).name, "R. Riquelme");
    assert_eq!(by_index(1).shirt_name, "RIQUELME");
    assert_eq!(data.players.len(), 3);
}

#[test]
fn club_squad_beats_national_and_first_club_wins() {
    let data = parse_option_file(&synthetic()).unwrap();
    let team = |i: u32| {
        data.players
            .iter()
            .find(|p| p.index == i)
            .unwrap()
            .team_index
    };
    assert_eq!(team(1), Some(73));
    assert_eq!(team(2), Some(75));
    assert_eq!(team(32768), Some(5));
}

#[test]
fn empty_clubs_are_skipped_and_national_names_are_built_in() {
    let data = parse_option_file(&synthetic()).unwrap();
    assert!(data.teams.iter().all(|t| t.index != 74));
    let nations: Vec<_> = data
        .teams
        .iter()
        .filter(|t| t.kind == TeamKind::National)
        .collect();
    assert_eq!(nations.len(), 64);
    assert_eq!(nations[0].name, "Austria");
    assert_eq!(nations[6].name, "England");
    assert_eq!(nations[63].name, "Classic Brazil");
}

#[test]
fn rejects_wrong_size_and_empty_input() {
    let err = parse_option_file(&[]).unwrap_err();
    assert_eq!(
        err,
        OptionFileError::WrongSize {
            expected: FILE_LENGTH,
            actual: 0
        }
    );
    let mut truncated = synthetic();
    truncated.pop();
    assert!(matches!(
        parse_option_file(&truncated),
        Err(OptionFileError::WrongSize { .. })
    ));
}

#[test]
fn flipped_byte_reports_the_damaged_block() {
    for (block, offset) in [(0, 20), (4, 100_000), (9, 1_180_000)] {
        let mut bytes = synthetic();
        bytes[BLOCK_START[block] + offset % BLOCK_SIZE[block]] ^= 0x01;
        assert!(matches!(
            parse_option_file(&bytes),
            Err(OptionFileError::ChecksumMismatch { block: b, .. }) if b == block
        ));
    }
}

#[test]
fn garbage_of_correct_size_never_panics() {
    let junk: Vec<u8> = (0..FILE_LENGTH).map(|i| (i * 31 % 251) as u8).collect();
    assert!(parse_option_file(&junk).is_err());
}

#[test]
fn cipher_is_invertible() {
    let mut data: Vec<u8> = (0..FILE_LENGTH).map(|i| (i % 253) as u8).collect();
    let original = data.clone();
    encipher_blocks(&mut data);
    assert_ne!(data, original);
    decrypt::decipher_blocks(&mut data);
    assert_eq!(data, original);
}
