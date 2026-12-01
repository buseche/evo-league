//! Fixed offsets of the PES6 option file (decrypted view). Sizes and strides
//! come from the format as implemented by existing editors.

pub const FILE_LENGTH: usize = 1_191_936;
pub const BLOCK_COUNT: usize = 10;
pub const BLOCK_START: [usize; BLOCK_COUNT] = [
    12, 5144, 9544, 14288, 37116, 657_956, 751_472, 763_804, 911_144, 1_170_520,
];
pub const BLOCK_SIZE: [usize; BLOCK_COUNT] = [
    4844, 1268, 4730, 22_816, 620_000, 93_501, 12_320, 147_328, 259_364, 21_032,
];
/// Block 0 is stored in clear (only covered by its checksum).
pub const FIRST_CIPHERED_BLOCK: usize = 1;

pub const CLUB_TABLE: usize = 751_472;
pub const CLUB_RECORD: usize = 88;
pub const CLUB_COUNT: usize = 140;
pub const CLUB_NAME_FIELD: usize = 49;
pub const CLUB_ABBR_OFFSET: usize = 49;
pub const CLUB_ABBR_LEN: usize = 3;

pub const PLAYER_TABLE: usize = 37_116;
pub const PLAYER_RECORD: usize = 124;
pub const PLAYER_COUNT: usize = 5000;
pub const PLAYER_NAME_FIELD: usize = 32;
pub const PLAYER_SHIRT_OFFSET: usize = 32;
pub const PLAYER_SHIRT_LEN: usize = 16;

pub const EDITED_PLAYER_TABLE: usize = 14_288;
pub const EDITED_PLAYER_COUNT: usize = 184;
pub const EDITED_PLAYER_BASE: u32 = 32_768;

pub const NATIONAL_SQUADS: usize = 664_372;
pub const NATIONAL_SLOTS: usize = 23;
pub const CLUB_SQUADS: usize = 667_730;
pub const CLUB_SLOTS: usize = 32;

/// Game squad number of club 0. Assumed (not verified against server traffic)
/// to be the team id the game sends to Sixserver, so ids stay comparable.
pub const CLUB_TEAM_BASE: u32 = 73;
