//! Detects the kind of an imported file from its first bytes (never trusts the extension alone).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Pdf,
    /// Uncompressed MusicXML (`.musicxml` / `.xml`).
    MusicXml,
    /// Compressed MusicXML (`.mxl`, a ZIP container).
    Mxl,
    Unknown,
}

pub fn sniff(bytes: &[u8]) -> InputKind {
    if bytes.starts_with(b"%PDF-") {
        return InputKind::Pdf;
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return InputKind::Mxl;
    }
    let head = &bytes[..bytes.len().min(4096)];
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let text = String::from_utf8_lossy(head);
    if text.contains("<score-partwise") || text.contains("<score-timewise") {
        return InputKind::MusicXml;
    }
    InputKind::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_formats() {
        assert_eq!(sniff(b"%PDF-1.7\n..."), InputKind::Pdf);
        assert_eq!(sniff(b"PK\x03\x04rest"), InputKind::Mxl);
        let xml = b"\xEF\xBB\xBF<?xml version=\"1.0\"?>\n<score-partwise version=\"4.0\">";
        assert_eq!(sniff(xml), InputKind::MusicXml);
        assert_eq!(sniff(b"hello"), InputKind::Unknown);
        assert_eq!(sniff(b""), InputKind::Unknown);
    }

    #[test]
    fn corpus_pdfs_are_detected_when_present() {
        // Uses the local, git-ignored corpus if it exists; silently skips in CI.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/scores");
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "pdf") {
                let bytes = std::fs::read(&p).unwrap();
                assert_eq!(sniff(&bytes), InputKind::Pdf, "{}", p.display());
            }
        }
    }
}
