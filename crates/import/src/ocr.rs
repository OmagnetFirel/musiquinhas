//! Text recognition through Tesseract, run as a separate process (sidecar).
//!
//! The executable comes from the optional recognition module (it ships inside the
//! Audiveris package's JavaCPP jars; see ADR 0013). We ask for TSV output to get word
//! boxes, which the chord-chart parser needs to align chords with lyrics.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{ImportError, Result};

#[derive(Debug, Clone)]
pub struct Tesseract {
    pub exe: PathBuf,
    /// Folder with `por.traineddata` and `eng.traineddata`.
    pub tessdata: PathBuf,
}

/// One recognized word with its box (pixels of the input image).
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub confidence: f32,
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    /// Tesseract layout ids: block / paragraph / line.
    pub block: u32,
    pub par: u32,
    pub line: u32,
}

impl Word {
    pub fn right(&self) -> u32 {
        self.left + self.width
    }
    pub fn center_x(&self) -> f32 {
        self.left as f32 + self.width as f32 / 2.0
    }
}

/// Characters a chord symbol can contain (used when re-reading chord tokens).
pub const CHORD_WHITELIST: &str = "ABCDEFGHabdgijmnorsu#b°º0123456789()/+-Δ♭♯";

impl Tesseract {
    pub fn check(&self) -> Result<()> {
        if !self.exe.is_file() {
            return Err(ImportError::Ocr(format!(
                "Tesseract não encontrado em {}",
                self.exe.display()
            )));
        }
        if !self.tessdata.join("por.traineddata").is_file() {
            return Err(ImportError::Ocr(
                "modelo de português (por.traineddata) ausente: atualize o módulo de reconhecimento"
                    .into(),
            ));
        }
        Ok(())
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.exe);
        cmd.env("TESSDATA_PREFIX", &self.tessdata)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // The executable sits next to its shared libraries.
        if let Some(dir) = self.exe.parent() {
            #[cfg(target_os = "linux")]
            cmd.env("LD_LIBRARY_PATH", dir);
            #[cfg(target_os = "macos")]
            cmd.env("DYLD_LIBRARY_PATH", dir);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
                let _ = dir;
            }
        }
        cmd
    }

    /// Recognizes all words of an image. `psm` 3 = automatic layout (handles columns).
    pub fn words(&self, image: &Path, psm: u8) -> Result<Vec<Word>> {
        self.check()?;
        let out = self
            .command()
            .arg(image)
            .arg("stdout")
            .args(["-l", "por+eng", "--psm", &psm.to_string()])
            .args(["-c", "tessedit_create_tsv=1"])
            .args(["-c", "preserve_interword_spaces=1"])
            .output()
            .map_err(|e| ImportError::Ocr(format!("não foi possível iniciar o Tesseract: {e}")))?;
        if !out.status.success() {
            return Err(ImportError::Ocr(
                String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            ));
        }
        Ok(parse_tsv(&String::from_utf8_lossy(&out.stdout)))
    }

    /// Re-reads one small image (a chord token) as a single word, restricted to chord
    /// characters. Returns the trimmed text.
    pub fn chord_token(&self, image: &Path, single_char: bool) -> Result<String> {
        self.check()?;
        let psm = if single_char { "10" } else { "8" };
        let out = self
            .command()
            .arg(image)
            .arg("stdout")
            .args(["-l", "eng", "--psm", psm])
            .args(["-c", &format!("tessedit_char_whitelist={CHORD_WHITELIST}")])
            .output()
            .map_err(|e| ImportError::Ocr(e.to_string()))?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }
}

/// Parses Tesseract's TSV output (level 5 rows are words).
pub fn parse_tsv(tsv: &str) -> Vec<Word> {
    tsv.lines()
        .skip(1)
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() < 12 || c[0] != "5" {
                return None;
            }
            let text = c[11].trim();
            let conf: f32 = c[10].parse().ok()?;
            if text.is_empty() || conf < 0.0 {
                return None;
            }
            let n = |i: usize| c[i].parse::<u32>().ok();
            Some(Word {
                text: text.to_owned(),
                confidence: conf,
                block: n(2)?,
                par: n(3)?,
                line: n(4)?,
                left: n(6)?,
                top: n(7)?,
                width: n(8)?,
                height: n(9)?,
            })
        })
        .collect()
}

/// Crops a word (with a margin) out of a PNG and saves it, for [`Tesseract::chord_token`].
pub fn crop_word_png(image: &image::DynamicImage, w: &Word, out: &Path) -> Result<()> {
    let m = (w.height / 3).max(6);
    let x = w.left.saturating_sub(m);
    let y = w.top.saturating_sub(m);
    let cw = (w.width + 2 * m)
        .min(image.width().saturating_sub(x))
        .max(1);
    let ch = (w.height + 2 * m)
        .min(image.height().saturating_sub(y))
        .max(1);
    // Upscale small tokens: Tesseract reads 30–40 px tall glyphs best.
    let crop = image.crop_imm(x, y, cw, ch);
    let scale = (48.0 / w.height.max(1) as f32).clamp(1.0, 4.0);
    let crop = crop.resize(
        (cw as f32 * scale) as u32,
        (ch as f32 * scale) as u32,
        image::imageops::FilterType::CatmullRom,
    );
    crop.save(out).map_err(|e| ImportError::Ocr(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tsv_words() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   4\t1\t2\t1\t1\t0\t100\t50\t600\t30\t-1\t\n\
                   5\t1\t2\t1\t1\t1\t380\t50\t40\t30\t95.8\tDm\n\
                   5\t1\t2\t1\t1\t2\t794\t50\t20\t30\t95.1\tG\n\
                   5\t1\t2\t1\t2\t1\t121\t90\t30\t28\t91.2\tEu\n\
                   5\t1\t2\t1\t2\t2\t160\t90\t5\t28\t95\t \n";
        let w = parse_tsv(tsv);
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].text, "Dm");
        assert_eq!((w[0].left, w[0].line, w[0].block), (380, 1, 2));
        assert_eq!(w[2].line, 2);
        assert!((w[1].center_x() - 804.0).abs() < 1e-6);
    }
}
