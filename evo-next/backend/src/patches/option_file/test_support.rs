//! Builds valid encrypted option files for tests (unit and integration). Not used by any
//! production code path.

use super::decrypt::{apply_pc_mask, block_checksum, encipher_blocks};
use super::layout::*;

pub struct SyntheticFile {
    plain: Vec<u8>,
}

fn put(plain: &mut [u8], at: usize, bytes: &[u8]) {
    plain[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Default for SyntheticFile {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntheticFile {
    pub fn new() -> Self {
        Self {
            plain: vec![0u8; FILE_LENGTH],
        }
    }

    /// `slot` is the club slot (0..140); its team index is `CLUB_TEAM_BASE + slot`.
    pub fn club(mut self, slot: usize, name: &str, abbr: &str) -> Self {
        let at = CLUB_TABLE + slot * CLUB_RECORD;
        put(&mut self.plain, at, name.as_bytes());
        put(&mut self.plain, at + CLUB_ABBR_OFFSET, abbr.as_bytes());
        self
    }

    /// Standard player records start at id 1.
    pub fn player(mut self, id: usize, name: &str, shirt: &str) -> Self {
        let at = PLAYER_TABLE + id * PLAYER_RECORD;
        let utf16: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        put(&mut self.plain, at, &utf16);
        put(&mut self.plain, at + PLAYER_SHIRT_OFFSET, shirt.as_bytes());
        self
    }

    pub fn club_squad(mut self, slot: usize, players: &[u16]) -> Self {
        let base = CLUB_SQUADS + slot * CLUB_SLOTS * 2;
        for (i, p) in players.iter().enumerate() {
            put(&mut self.plain, base + i * 2, &p.to_le_bytes());
        }
        self
    }

    pub fn seal(mut self) -> Vec<u8> {
        encipher_blocks(&mut self.plain);
        for (block, start) in BLOCK_START.iter().enumerate() {
            let sum = block_checksum(&self.plain, block);
            put(&mut self.plain, start - 8, &sum.to_le_bytes());
        }
        apply_pc_mask(&mut self.plain);
        self.plain
    }
}
