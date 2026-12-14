//! Optical music recognition through Audiveris, run as a separate process (sidecar).
//!
//! Audiveris (AGPL-3.0) is an optional module: the app installs it on demand. We only
//! spawn it and read its output, so no code is linked.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::{ImportError, Result};

/// A located Audiveris installation.
#[derive(Debug, Clone)]
pub struct Audiveris {
    /// Launcher (Audiveris.exe, the .app's MacOS/Audiveris, or bin/Audiveris).
    pub exe: PathBuf,
    /// Folder holding `eng.traineddata` (Tesseract *legacy* model; see ADR 0011).
    pub tessdata: PathBuf,
}

/// Steps Audiveris logs as `StepMonitoring … | STEP`, in order. Used for progress.
const STEPS: &[&str] = &[
    "LOAD",
    "BINARY",
    "SCALE",
    "GRID",
    "HEADERS",
    "STEM_SEEDS",
    "BEAMS",
    "LEDGERS",
    "HEADS",
    "STEMS",
    "REDUCTION",
    "CUE_BEAMS",
    "TEXTS",
    "MEASURES",
    "CHORDS",
    "CURVES",
    "SYMBOLS",
    "LINKS",
    "RHYTHMS",
    "PAGE",
];

#[derive(Debug, Clone, PartialEq)]
pub enum OmrEvent {
    /// 0..1 overall progress, with the current step name.
    Step {
        progress: f32,
        step: String,
        sheet: Option<u32>,
    },
    /// Raw log line (for diagnostics).
    Log(String),
}

/// Parses one Audiveris log line into a progress event, if it is one.
pub fn parse_progress(line: &str, sheets: u32) -> Option<OmrEvent> {
    if !line.contains("StepMonitoring") {
        return None;
    }
    let step = line.rsplit('|').next()?.trim();
    let idx = STEPS.iter().position(|s| *s == step)?;
    // "[book#2]" or "[book]" prefix tells which sheet when there are several.
    let sheet = line
        .split('#')
        .nth(1)
        .and_then(|s| s.split(']').next())
        .and_then(|s| s.trim().parse::<u32>().ok());
    let sheets = sheets.max(1) as f32;
    let done_sheets = sheet.map_or(0.0, |s| (s.saturating_sub(1)) as f32);
    let within = (idx + 1) as f32 / STEPS.len() as f32;
    Some(OmrEvent::Step {
        progress: ((done_sheets + within) / sheets).min(1.0),
        step: step.to_owned(),
        sheet,
    })
}

impl Audiveris {
    pub fn check(&self) -> Result<()> {
        if !self.exe.is_file() {
            return Err(ImportError::Omr(format!(
                "Audiveris não encontrado em {}",
                self.exe.display()
            )));
        }
        // Without this file Audiveris silently loses tempos, lyrics and chord symbols.
        if !self.tessdata.join("eng.traineddata").is_file() {
            return Err(ImportError::Omr(
                "eng.traineddata ausente: reinstale o módulo de reconhecimento".into(),
            ));
        }
        Ok(())
    }

    /// Transcribes a PDF or image into MusicXML. Returns the `.mxl` bytes.
    ///
    /// `sheets` is the expected number of pages (for progress only).
    pub fn transcribe(
        &self,
        input: &Path,
        work_dir: &Path,
        sheets: u32,
        cancel: Arc<AtomicBool>,
        mut on_event: impl FnMut(OmrEvent),
    ) -> Result<Vec<u8>> {
        self.check()?;
        std::fs::create_dir_all(work_dir).map_err(io)?;

        let mut cmd = Command::new(&self.exe);
        cmd.arg("-batch");
        // Off by default in Audiveris: chord symbols (lead sheets) and lyrics. The OCR
        // language stays English: adding Portuguese loses tempo marks (corpus, ADR 0022).
        for constant in [
            "org.audiveris.omr.sheet.ProcessingSwitches.chordNames=true",
            "org.audiveris.omr.sheet.ProcessingSwitches.lyrics=true",
        ] {
            cmd.arg("-constant").arg(constant);
        }
        cmd.arg("-export")
            .arg("-output")
            .arg(work_dir)
            .arg("--")
            .arg(input)
            .env("TESSDATA_PREFIX", &self.tessdata)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| ImportError::Omr(format!("não foi possível iniciar o Audiveris: {e}")))?;

        // stderr is drained on its own thread so the pipe never fills up.
        let stderr = child.stderr.take();
        let err_thread = std::thread::spawn(move || {
            let mut tail = Vec::new();
            if let Some(s) = stderr {
                for line in BufReader::new(s).lines().map_while(std::result::Result::ok) {
                    tail.push(line);
                    if tail.len() > 40 {
                        tail.remove(0);
                    }
                }
            }
            tail
        });

        let mut tail: Vec<String> = Vec::new();
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ImportError::Cancelled);
                }
                if let Some(ev) = parse_progress(&line, sheets) {
                    on_event(ev);
                }
                tail.push(line.clone());
                if tail.len() > 40 {
                    tail.remove(0);
                }
                on_event(OmrEvent::Log(line));
            }
        }
        let status = loop {
            if let Some(s) = child.try_wait().map_err(io)? {
                break s;
            }
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ImportError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        tail.extend(err_thread.join().unwrap_or_default());

        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match find_mxl(work_dir, &stem) {
            Some(p) => std::fs::read(p).map_err(io),
            None => Err(ImportError::Omr(format!(
                "o Audiveris não gerou a partitura (código {}).\n{}",
                status.code().unwrap_or(-1),
                tail.iter()
                    .filter(|l| l.contains("WARN")
                        || l.contains("ERROR")
                        || l.contains("Exception"))
                    .take(8)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
            ))),
        }
    }
}

/// Audiveris writes `<stem>.mxl`, or `<stem>.mvt1.mxl`, `<stem>.mvt2.mxl`… for movements.
fn find_mxl(dir: &Path, stem: &str) -> Option<PathBuf> {
    let direct = dir.join(format!("{stem}.mxl"));
    if direct.is_file() {
        return Some(direct);
    }
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "mxl")
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(stem))
        })
        .collect();
    candidates.sort();
    candidates.into_iter().next()
}

fn io(e: std::io::Error) -> ImportError {
    ImportError::Omr(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_progress_lines() {
        let l = "INFO  [binks-sake]            StepMonitoring 98   | RHYTHMS";
        let Some(OmrEvent::Step {
            progress,
            step,
            sheet,
        }) = parse_progress(l, 1)
        else {
            panic!("not parsed");
        };
        assert_eq!(step, "RHYTHMS");
        assert_eq!(sheet, None);
        assert!((progress - 19.0 / 20.0).abs() < 1e-6);

        let l2 = "INFO  [livro#2]  StepMonitoring 98   | LOAD";
        let Some(OmrEvent::Step {
            progress, sheet, ..
        }) = parse_progress(l2, 2)
        else {
            panic!("not parsed");
        };
        assert_eq!(sheet, Some(2));
        assert!((progress - (1.0 + 1.0 / 20.0) / 2.0).abs() < 1e-6);

        assert_eq!(parse_progress("INFO Book stored", 1), None);
        assert_eq!(parse_progress("x StepMonitoring 1 | UNKNOWN", 1), None);
    }

    #[test]
    fn missing_install_is_reported() {
        let a = Audiveris {
            exe: PathBuf::from("/nope/Audiveris"),
            tessdata: PathBuf::from("/nope"),
        };
        assert!(matches!(a.check(), Err(ImportError::Omr(_))));
    }

    #[test]
    fn finds_movement_outputs() {
        let dir = std::env::temp_dir().join(format!("mq-omr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("song.mvt2.mxl"), b"2").unwrap();
        std::fs::write(dir.join("song.mvt1.mxl"), b"1").unwrap();
        assert_eq!(
            find_mxl(&dir, "song").unwrap().file_name().unwrap(),
            "song.mvt1.mxl"
        );
        std::fs::write(dir.join("song.mxl"), b"0").unwrap();
        assert_eq!(
            find_mxl(&dir, "song").unwrap().file_name().unwrap(),
            "song.mxl"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}
