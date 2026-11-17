//! Import pipelines.
//! Phase 1: MusicXML / MXL. PDF -> OMR (phase 2) and OCR (phase 3) follow.

pub mod musicxml;
pub mod sniff;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("formato de arquivo não reconhecido")]
    UnknownFormat,
    #[error("PDF ainda não é suportado nesta versão")]
    PdfNotYetSupported,
    #[error("arquivo .mxl inválido: {0}")]
    InvalidMxl(String),
    #[error("MusicXML inválido: {0}")]
    InvalidXml(String),
    #[error("texto com codificação inválida")]
    Encoding,
}

pub type Result<T> = std::result::Result<T, ImportError>;

/// Lowercase hex SHA-256 of the original bytes (used for de-duplication).
pub fn file_hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hash_is_stable_hex() {
        assert_eq!(
            super::file_hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
