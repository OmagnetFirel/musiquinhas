//! MusicXML (`.musicxml`/`.xml`) and compressed MusicXML (`.mxl`) loading.
//!
//! We keep the MusicXML text as-is (normalized to UTF-8) and extract only the
//! metadata the library needs. Rendering and MIDI come from Verovio.

use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::sniff::{sniff, InputKind};
use crate::{ImportError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicXmlDoc {
    /// Normalized UTF-8 MusicXML text.
    pub xml: String,
    pub title: Option<String>,
    pub composer: Option<String>,
    pub parts: Vec<PartInfo>,
}

/// Reads MusicXML or MXL bytes. PDFs and unknown inputs are rejected.
pub fn read(bytes: &[u8]) -> Result<MusicXmlDoc> {
    let xml = match sniff(bytes) {
        InputKind::MusicXml => decode_text(bytes)?,
        InputKind::Mxl => decode_text(&extract_mxl(bytes)?)?,
        InputKind::Pdf => return Err(ImportError::PdfNotYetSupported),
        InputKind::Unknown => {
            // UTF-16 files are not caught by the sniffer's ASCII check.
            let text = decode_text(bytes).map_err(|_| ImportError::UnknownFormat)?;
            if !(text.contains("<score-partwise") || text.contains("<score-timewise")) {
                return Err(ImportError::UnknownFormat);
            }
            text
        }
    };
    let xml = normalize_declaration(&xml);
    let (title, composer, parts) = metadata(&xml)?;
    Ok(MusicXmlDoc {
        xml,
        title,
        composer,
        parts,
    })
}

/// Picks the root score file inside an `.mxl` container.
fn extract_mxl(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| ImportError::InvalidMxl(e.to_string()))?;

    let mut rootfile = None;
    if let Ok(mut f) = zip.by_name("META-INF/container.xml") {
        let mut s = String::new();
        if f.read_to_string(&mut s).is_ok() {
            rootfile = container_rootfile(&s);
        }
    }
    let name = match rootfile {
        Some(r) => r,
        None => zip
            .file_names()
            .find(|n| {
                !n.starts_with("META-INF/") && (n.ends_with(".xml") || n.ends_with(".musicxml"))
            })
            .map(str::to_owned)
            .ok_or_else(|| ImportError::InvalidMxl("nenhuma partitura no arquivo".into()))?,
    };
    let mut f = zip
        .by_name(&name)
        .map_err(|e| ImportError::InvalidMxl(format!("{name}: {e}")))?;
    let mut out = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut out)
        .map_err(|e| ImportError::InvalidMxl(e.to_string()))?;
    Ok(out)
}

fn container_rootfile(xml: &str) -> Option<String> {
    let mut r = Reader::from_str(xml);
    loop {
        match r.read_event() {
            Ok(Event::Empty(e) | Event::Start(e)) if e.local_name().as_ref() == b"rootfile" => {
                let attr = e.try_get_attribute("full-path").ok().flatten()?;
                return attr.unescape_value().ok().map(|v| v.into_owned());
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

/// Decodes UTF-8 (with or without BOM) or UTF-16 (LE/BE with BOM).
fn decode_text(bytes: &[u8]) -> Result<String> {
    let utf16 = |b: &[u8], le: bool| -> Result<String> {
        let units: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|_| ImportError::Encoding)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => {
            String::from_utf8(rest.to_vec()).map_err(|_| ImportError::Encoding)
        }
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| ImportError::Encoding),
    }
}

/// The text is now UTF-8: make the XML declaration say so.
fn normalize_declaration(xml: &str) -> String {
    let trimmed = xml.trim_start();
    if let Some(rest) = trimmed.strip_prefix("<?xml") {
        if let Some(end) = rest.find("?>") {
            return format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}",
                &rest[end + 2..]
            );
        }
    }
    trimmed.to_owned()
}

type Meta = (Option<String>, Option<String>, Vec<PartInfo>);

fn metadata(xml: &str) -> Result<Meta> {
    let mut r = Reader::from_str(xml);
    r.config_mut().trim_text(true);

    let mut work_title = None;
    let mut movement_title = None;
    let mut composer = None;
    let mut parts = Vec::new();

    // Which text node we are currently collecting.
    #[derive(PartialEq)]
    enum Slot {
        None,
        WorkTitle,
        MovementTitle,
        Composer,
        PartName,
    }
    let mut slot = Slot::None;
    let mut current_part: Option<String> = None;
    let mut saw_root = false;

    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"score-partwise" | b"score-timewise" => saw_root = true,
                b"work-title" => slot = Slot::WorkTitle,
                b"movement-title" => slot = Slot::MovementTitle,
                b"creator" => {
                    let is_composer = e
                        .try_get_attribute("type")
                        .ok()
                        .flatten()
                        .is_some_and(|a| a.value.as_ref() == b"composer");
                    if is_composer && composer.is_none() {
                        slot = Slot::Composer;
                    }
                }
                b"score-part" => {
                    current_part = e
                        .try_get_attribute("id")
                        .ok()
                        .flatten()
                        .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()));
                }
                b"part-name" if current_part.is_some() => slot = Slot::PartName,
                // Metadata lives before the first <part>: stop early on big files.
                b"part" => break,
                _ => {}
            },
            Ok(Event::Text(t)) if slot != Slot::None => {
                let text = t
                    .unescape()
                    .map_err(|e| ImportError::InvalidXml(e.to_string()))?
                    .trim()
                    .to_owned();
                if !text.is_empty() {
                    match slot {
                        Slot::WorkTitle => work_title = Some(text),
                        Slot::MovementTitle => movement_title = Some(text),
                        Slot::Composer => composer = Some(text),
                        Slot::PartName => {
                            if let Some(id) = current_part.take() {
                                parts.push(PartInfo { id, name: text });
                            }
                        }
                        Slot::None => {}
                    }
                }
                slot = Slot::None;
            }
            Ok(Event::End(e)) => {
                if e.local_name().as_ref() == b"score-part" {
                    if let Some(id) = current_part.take() {
                        // part without a name
                        parts.push(PartInfo {
                            name: id.clone(),
                            id,
                        });
                    }
                }
                slot = Slot::None;
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(ImportError::InvalidXml(e.to_string())),
            _ => {}
        }
    }
    if !saw_root {
        return Err(ImportError::InvalidXml(
            "elemento <score-partwise> ausente".into(),
        ));
    }
    Ok((work_title.or(movement_title), composer, parts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<score-partwise version="4.0">
  <work><work-title>Asa &amp; Branca</work-title></work>
  <identification>
    <creator type="lyricist">Humberto Teixeira</creator>
    <creator type="composer">Luiz Gonzaga</creator>
  </identification>
  <part-list>
    <score-part id="P1"><part-name>Flauta</part-name></score-part>
    <score-part id="P2"><part-name>Piano</part-name></score-part>
  </part-list>
  <part id="P1"><measure number="1"/></part>
  <part id="P2"><measure number="1"/></part>
</score-partwise>"#;

    #[test]
    fn reads_plain_musicxml_metadata() {
        let doc = read(SAMPLE.as_bytes()).unwrap();
        assert_eq!(doc.title.as_deref(), Some("Asa & Branca"));
        assert_eq!(doc.composer.as_deref(), Some("Luiz Gonzaga"));
        assert_eq!(
            doc.parts
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["Flauta", "Piano"]
        );
        assert!(doc
            .xml
            .starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    }

    #[test]
    fn falls_back_to_movement_title() {
        let xml = SAMPLE
            .replace("<work><work-title>Asa &amp; Branca</work-title></work>", "")
            .replace(
                "<identification>",
                "<movement-title>Minueto</movement-title><identification>",
            );
        assert_eq!(
            read(xml.as_bytes()).unwrap().title.as_deref(),
            Some("Minueto")
        );
    }

    #[test]
    fn decodes_utf16_with_bom() {
        let xml = SAMPLE.replace("UTF-8", "UTF-16");
        let mut bytes = vec![0xFF, 0xFE];
        for u in xml.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        let doc = read(&bytes).unwrap();
        assert_eq!(doc.composer.as_deref(), Some("Luiz Gonzaga"));
        assert!(doc.xml.contains("encoding=\"UTF-8\""));
    }

    fn mxl(with_container: bool) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            z.start_file("mimetype", opts).unwrap();
            z.write_all(b"application/vnd.recordare.musicxml").unwrap();
            if with_container {
                z.start_file("META-INF/container.xml", opts).unwrap();
                z.write_all(br#"<?xml version="1.0"?><container><rootfiles><rootfile full-path="score/song.xml" media-type="application/vnd.recordare.musicxml+xml"/></rootfiles></container>"#).unwrap();
                z.start_file("score/decoy.xml", opts).unwrap();
                z.write_all(b"<not-a-score/>").unwrap();
            }
            z.start_file("score/song.xml", opts).unwrap();
            z.write_all(SAMPLE.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn reads_mxl_via_container_and_without_it() {
        for with_container in [true, false] {
            let doc = read(&mxl(with_container)).unwrap();
            assert_eq!(doc.title.as_deref(), Some("Asa & Branca"));
        }
    }

    #[test]
    fn rejects_pdf_and_garbage() {
        assert!(matches!(
            read(b"%PDF-1.4"),
            Err(ImportError::PdfNotYetSupported)
        ));
        assert!(matches!(read(b"hello"), Err(ImportError::UnknownFormat)));
        assert!(read(b"PK\x03\x04broken").is_err());
    }

    #[test]
    fn reads_generated_fixtures() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/musicxml");
        let doc = read(&std::fs::read(format!("{dir}/ode-to-joy.musicxml")).unwrap()).unwrap();
        assert_eq!(doc.title.as_deref(), Some("Ode à Alegria"));
        assert_eq!(doc.parts.len(), 2);
    }
}
