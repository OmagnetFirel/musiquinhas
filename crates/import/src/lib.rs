//! Import pipelines.
//! Phase 1: MusicXML / MXL. PDF -> OMR (phase 2) and OCR (phase 3) follow.

pub mod analyze;
pub mod chart;
pub mod classify;
pub mod musicxml;
pub mod ocr;
pub mod omr;
pub mod pdf;
pub mod repair;
pub mod sniff;
pub mod vector;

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
    #[error("erro ao ler o PDF: {0}")]
    Pdf(String),
    #[error("reconhecimento falhou: {0}")]
    Omr(String),
    #[error("OCR falhou: {0}")]
    Ocr(String),
    #[error("importação cancelada")]
    Cancelled,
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
