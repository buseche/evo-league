use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum OptionFileError {
    #[error("unexpected option file size: expected {expected} bytes, got {actual}")]
    WrongSize { expected: usize, actual: usize },
    #[error(
        "checksum mismatch in block {block}: stored {stored:#010x}, computed {computed:#010x}"
    )]
    ChecksumMismatch {
        block: usize,
        stored: u32,
        computed: u32,
    },
}
