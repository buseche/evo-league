//! Container handling: size check, PC byte mask, per-block checksum and the
//! additive word cipher. Pure functions over byte slices.

use super::error::OptionFileError;
use super::keys::{BLOCK_KEY, PC_XOR_KEY};
use super::layout::{BLOCK_COUNT, BLOCK_SIZE, BLOCK_START, FILE_LENGTH, FIRST_CIPHERED_BLOCK};

const MASK: u32 = 0x7ab3_684c;

fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

fn put(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Word offsets of a block; a trailing partial word is never ciphered.
fn block_words(block: usize) -> impl Iterator<Item = usize> {
    let start = BLOCK_START[block];
    (start..start + BLOCK_SIZE[block] - BLOCK_SIZE[block] % 4).step_by(4)
}

pub fn apply_pc_mask(data: &mut [u8]) {
    for (i, byte) in data.iter_mut().enumerate() {
        *byte ^= PC_XOR_KEY[i % PC_XOR_KEY.len()];
    }
}

pub fn block_checksum(data: &[u8], block: usize) -> u32 {
    block_words(block).fold(0u32, |acc, at| acc.wrapping_add(word(data, at)))
}

/// Checksums are stored just before each block and cover the still-ciphered words.
pub fn verify_checksums(data: &[u8]) -> Result<(), OptionFileError> {
    for (block, start) in BLOCK_START.iter().enumerate() {
        let stored = word(data, start - 8);
        let computed = block_checksum(data, block);
        if stored != computed {
            return Err(OptionFileError::ChecksumMismatch {
                block,
                stored,
                computed,
            });
        }
    }
    Ok(())
}

fn transform_blocks(data: &mut [u8], step: impl Fn(u32, u32) -> u32) {
    for block in FIRST_CIPHERED_BLOCK..BLOCK_COUNT {
        for (k, at) in block_words(block).enumerate() {
            let value = step(word(data, at), BLOCK_KEY[k % BLOCK_KEY.len()]);
            put(data, at, value);
        }
    }
}

pub fn decipher_blocks(data: &mut [u8]) {
    transform_blocks(data, |c, key| {
        (c.wrapping_sub(key).wrapping_add(MASK)) ^ MASK
    });
}

/// Inverse of `decipher_blocks`; only used to build fixtures (see `test_support`).
pub fn encipher_blocks(data: &mut [u8]) {
    transform_blocks(data, |p, key| {
        key.wrapping_add((p ^ MASK).wrapping_sub(MASK))
    });
}

/// Validates the file and returns the plain (deciphered) bytes.
pub fn open_container(bytes: &[u8]) -> Result<Vec<u8>, OptionFileError> {
    if bytes.len() != FILE_LENGTH {
        return Err(OptionFileError::WrongSize {
            expected: FILE_LENGTH,
            actual: bytes.len(),
        });
    }
    let mut data = bytes.to_vec();
    apply_pc_mask(&mut data);
    verify_checksums(&data)?;
    decipher_blocks(&mut data);
    Ok(data)
}
