use thiserror::Error;

#[derive(Debug, Error, uniffi::Error)]
pub enum ReaderError {
    #[error("Invalid document data: {msg}")]
    InvalidData { msg: String },
    #[error("Unsupported or unrecognized format: {msg}")]
    UnsupportedFormat { msg: String },
    #[error("IO / archive error: {msg}")]
    Archive { msg: String },
    #[error("Syntax error at line {line}, column {column}: {msg}")]
    SyntaxError { line: u32, column: u32, msg: String },
}
