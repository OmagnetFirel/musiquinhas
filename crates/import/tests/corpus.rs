//! Corpus integration test: classify all 10 PDFs, run OMR on the vector scores and compare
//! with `fixtures/expected/*.yaml`. Writes `reports/accuracy.md` and `reports/omr/*.mxl`.
//!
//! Slow (Audiveris takes ~1 min per page), so it is ignored by default:
//!
//!   pnpm test:corpus
//!
//! Needs the local corpus (`fixtures/scores`, not in git), PDFium (`pnpm fetch:pdfium`) and the
//! OMR module (installed from the app, or `MUSIQUINHAS_AUDIVERIS_EXE` + `MUSIQUINHAS_TESSDATA`).
//! OMR results are cached in `reports/omr/`; set `MUSIQUINHAS_OMR_FRESH=1` to redo them.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use musiquinhas_import::analyze::{summarize, ScoreSummary};
use musiquinhas_import::chart;
use musiquinhas_import::classify::{classify, DocKind};
use musiquinhas_import::musicxml;
use musiquinhas_import::ocr::{crop_word_png, Tesseract};
use musiquinhas_import::omr::Audiveris;
use musiquinhas_import::pdf::PdfiumLib;
use serde::Deserialize;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[derive(Debug, Deserialize)]
struct Expected {
    file: String,
    kind: String,
    pages: usize,
    measures: Option<usize>,
    staves: Option<usize>,
    key_fifths: Option<i32>,
    time_signatures: Option<Vec<String>>,
    tempo: Option<f64>,
    #[serde(default)]
    tempo_required: bool,
    tempo_changes: Option<usize>,
    repeats: Option<bool>,
    endings: Option<bool>,
    lyrics: Option<bool>,
    chord_symbols: Option<usize>,
    octave_shift: Option<bool>,
    notes: Option<String>,
    title: Option<String>,
    chords: Option<Vec<String>>,
    sections: Option<usize>,
}

fn tesseract() -> Option<Tesseract> {
    if let (Ok(exe), Ok(tess)) = (
        std::env::var("MUSIQUINHAS_TESSERACT_EXE"),
        std::env::var("MUSIQUINHAS_TESSDATA"),
    ) {
        return Some(Tesseract {
            exe: exe.into(),
            tessdata: tess.into(),
        });
    }
    let dir = std::env::var("APPDATA")
        .ok()
        .map(|a| PathBuf::from(a).join("app.musiquinhas.desktop/modules/audiveris-5.11.0"))?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("module.json")).ok()?).ok()?;
    Some(Tesseract {
        exe: dir.join(manifest["tesseract"].as_str()?),
        tessdata: dir.join("tessdata"),
    })
}

/// Longest common subsequence length (chord sequence similarity).
fn lcs(a: &[String], b: &[String]) -> usize {
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            dp[i][j] = if a[i - 1] == b[j - 1] {
                dp[i - 1][j - 1] + 1
            } else {
                dp[i - 1][j].max(dp[i][j - 1])
            };
        }
    }
    dp[a.len()][b.len()]
}

/// OCR + chart building for a chord-sheet PDF (same pipeline as the app).
fn read_chart(lib: &PdfiumLib, t: &Tesseract, pdf: &Path) -> chart::ChartDraft {
    let png = lib.page_region_png(pdf, 0, None, 300.0).unwrap();
    let dir = std::env::temp_dir().join(format!("mq-corpus-ocr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("page.png");
    std::fs::write(&page, &png).unwrap();
    let img = image::load_from_memory(&png).unwrap();
    let words = t.words(&page, 3).unwrap();
    let mut n = 0;
    chart::build(&words, img.width(), 4.0, |w| {
        n += 1;
        let p = dir.join(format!("t{n}.png"));
        crop_word_png(&img, w, &p).ok()?;
        t.chord_token(&p, w.width <= w.height * 3 / 2).ok()
    })
}

fn audiveris() -> Option<Audiveris> {
    if let (Ok(exe), Ok(tess)) = (
        std::env::var("MUSIQUINHAS_AUDIVERIS_EXE"),
        std::env::var("MUSIQUINHAS_TESSDATA"),
    ) {
        return Some(Audiveris {
            exe: exe.into(),
            tessdata: tess.into(),
        });
    }
    // Module installed by the app.
    let base = if cfg!(windows) {
        std::env::var("APPDATA").ok().map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join(".local/share"))
    }?;
    let dir = base.join("app.musiquinhas.desktop/modules/audiveris-5.11.0");
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("module.json")).ok()?).ok()?;
    Some(Audiveris {
        exe: dir.join(manifest["exe"].as_str()?),
        tessdata: dir.join("tessdata"),
    })
}

struct Check {
    name: &'static str,
    ok: bool,
    expected: String,
    got: String,
}

fn check(out: &mut Vec<Check>, name: &'static str, expected: String, got: String, ok: bool) {
    out.push(Check {
        name,
        ok,
        expected,
        got,
    });
}

fn compare(e: &Expected, s: &ScoreSummary) -> Vec<Check> {
    let mut c = Vec::new();
    if let Some(m) = e.measures {
        check(
            &mut c,
            "compassos",
            m.to_string(),
            s.measures.to_string(),
            m == s.measures,
        );
    }
    if let Some(st) = e.staves {
        check(
            &mut c,
            "pautas",
            st.to_string(),
            s.staves.to_string(),
            st == s.staves,
        );
    }
    if let Some(k) = e.key_fifths {
        // No <key> element means no key signature (C major / A minor).
        let got = s.keys.first().copied().unwrap_or(0);
        check(&mut c, "armadura", k.to_string(), got.to_string(), got == k);
    }
    if let Some(ts) = &e.time_signatures {
        check(
            &mut c,
            "fórmula de compasso",
            ts.join(" → "),
            s.time_signatures.join(" → "),
            *ts == s.time_signatures,
        );
    }
    {
        let got = s.tempos.first().copied();
        let ok = match e.tempo {
            Some(t) => got.is_some_and(|g| (g - t).abs() < 1.0),
            None => got.is_none(),
        };
        check(
            &mut c,
            "andamento",
            e.tempo.map_or("–".into(), |t| format!("{t}")),
            got.map_or("–".into(), |t| format!("{t}")),
            ok,
        );
    }
    if let Some(n) = e.tempo_changes {
        check(
            &mut c,
            "mudanças de andamento",
            n.to_string(),
            s.tempos.len().to_string(),
            n == s.tempos.len(),
        );
    }
    if let Some(r) = e.repeats {
        check(
            &mut c,
            "ritornelo",
            r.to_string(),
            (s.repeats > 0).to_string(),
            r == (s.repeats > 0),
        );
    }
    if let Some(r) = e.endings {
        check(
            &mut c,
            "casas 1ª/2ª",
            r.to_string(),
            (s.endings > 0).to_string(),
            r == (s.endings > 0),
        );
    }
    if let Some(l) = e.lyrics {
        check(
            &mut c,
            "letra",
            l.to_string(),
            (s.lyrics > 0).to_string(),
            l == (s.lyrics > 0),
        );
    }
    if let Some(n) = e.chord_symbols {
        // Within 20% (or exact when zero).
        let ok = if n == 0 {
            s.chord_symbols == 0
        } else {
            (s.chord_symbols as f64 - n as f64).abs() <= n as f64 * 0.2
        };
        check(
            &mut c,
            "cifras",
            n.to_string(),
            s.chord_symbols.to_string(),
            ok,
        );
    }
    if let Some(o) = e.octave_shift {
        check(
            &mut c,
            "8va",
            o.to_string(),
            (s.octave_shifts > 0).to_string(),
            o == (s.octave_shifts > 0),
        );
    }
    c
}

fn kind_name(k: DocKind) -> &'static str {
    match k {
        DocKind::Score => "score",
        DocKind::ChordChart => "chord_chart",
        DocKind::Book => "book",
    }
}

#[test]
#[ignore = "slow: runs Audiveris on the local corpus (pnpm test:corpus)"]
fn corpus_accuracy_report() {
    let root = PathBuf::from(ROOT);
    let scores = root.join("fixtures/scores");
    let lib = PdfiumLib::new(root.join("apps/desktop/src-tauri/resources/pdfium"));
    if !scores.is_dir() || !lib.is_available() {
        eprintln!("skipping: corpus or PDFium missing");
        return;
    }
    let omr = audiveris();
    let fresh = std::env::var("MUSIQUINHAS_OMR_FRESH").is_ok();
    let out_dir = root.join("reports/omr");
    std::fs::create_dir_all(&out_dir).unwrap();

    let mut expectations: Vec<(String, Expected)> =
        std::fs::read_dir(root.join("fixtures/expected"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "yaml"))
            .map(|e| {
                let name = e.path().file_stem().unwrap().to_string_lossy().into_owned();
                let y: Expected = serde_yaml::from_str(&std::fs::read_to_string(e.path()).unwrap())
                    .unwrap_or_else(|err| panic!("{name}.yaml: {err}"));
                (name, y)
            })
            .collect();
    expectations.sort_by(|a, b| a.0.cmp(&b.0));

    let mut md = String::new();
    writeln!(md, "# Relatório de acurácia do OMR\n").unwrap();
    writeln!(
        md,
        "Gerado por `pnpm test:corpus`. Audiveris 5.11.0, sem correção manual. \
         Esperado em `fixtures/expected/`.\n"
    )
    .unwrap();
    writeln!(
        md,
        "| Arquivo | Tipo esperado | Classificado | Acertos (OMR) | Tempo de OMR | Acertos (vetorial) |"
    )
    .unwrap();
    writeln!(md, "|---|---|---|---|---|---|").unwrap();
    let vector_dir = root.join("reports/vector");
    std::fs::create_dir_all(&vector_dir).unwrap();
    let mut details = String::new();
    let mut failures = Vec::new();

    for (name, exp) in &expectations {
        let pdf = scores.join(&exp.file);
        if !pdf.is_file() {
            writeln!(
                md,
                "| {name} | {} | (arquivo ausente) | – | – | – |",
                exp.kind
            )
            .unwrap();
            continue;
        }
        let info = lib.inspect(&pdf).unwrap();
        let class = classify(info.page_count, &info.pages, &info.fonts);
        let class_ok = kind_name(class.kind) == exp.kind && info.page_count == exp.pages;
        if !class_ok {
            failures.push(format!("{name}: classificado como {:?}", class.kind));
        }

        let mut row_score = "–".to_owned();
        let mut row_time = "–".to_owned();
        let mut row_vector = "–".to_owned();
        if exp.kind == "score" {
            // Vector reading (notation-program PDFs): docs/adr/0023.
            let t = Instant::now();
            match musiquinhas_import::vector::convert(&lib, &pdf, None, None) {
                Ok(v) => {
                    let ms = t.elapsed().as_millis();
                    std::fs::write(vector_dir.join(format!("{name}.musicxml")), &v.musicxml)
                        .unwrap();
                    let summary = summarize(&v.musicxml).unwrap();
                    let checks = compare(exp, &summary);
                    let hits = checks.iter().filter(|c| c.ok).count();
                    row_vector = format!(
                        "{hits}/{} ({:.0}%), {} de {} compassos fecham, {ms} ms",
                        checks.len(),
                        hits as f64 * 100.0 / checks.len() as f64,
                        v.report.closed,
                        v.report.measures
                    );
                    writeln!(
                        details,
                        "
## {name} (vetorial)
"
                    )
                    .unwrap();
                    writeln!(
                        details,
                        "| Item | Esperado | Obtido | |
|---|---|---|---|"
                    )
                    .unwrap();
                    for c in &checks {
                        writeln!(
                            details,
                            "| {} | {} | {} | {} |",
                            c.name,
                            c.expected,
                            c.got,
                            if c.ok { "✓" } else { "✕" }
                        )
                        .unwrap();
                    }
                    writeln!(
                        details,
                        "
Notas: {}. Ligaduras: {}. Quiálteras: {}. Cifras: {}. Sílabas: {}.",
                        v.report.notes,
                        v.report.ties,
                        v.report.tuplets,
                        v.report.chord_symbols,
                        v.report.lyrics
                    )
                    .unwrap();
                }
                Err(e) => row_vector = format!("não se aplica ({e})"),
            }
        }
        if exp.kind == "chord_chart" {
            if let (Some(t), Some(want)) = (tesseract(), &exp.chords) {
                let start = Instant::now();
                let draft = read_chart(&lib, &t, &pdf);
                row_time = format!("{:.1} s (OCR)", start.elapsed().as_secs_f32());
                let got: Vec<String> = draft
                    .sections
                    .iter()
                    .flat_map(|s| s.lines.iter())
                    .flat_map(|l| l.chords.iter())
                    .map(|c| c.symbol.clone())
                    .collect();
                let common = lcs(want, &got);
                let pct = common as f64 * 100.0 / want.len().max(got.len()).max(1) as f64;
                row_score = format!("acordes {common}/{} ({pct:.0}%)", want.len());
                writeln!(
                    details,
                    "
## {name}
"
                )
                .unwrap();
                writeln!(
                    details,
                    "| Item | Esperado | Obtido | |
|---|---|---|---|"
                )
                .unwrap();
                let title_ok = exp.title.as_deref() == draft.title.as_deref();
                writeln!(
                    details,
                    "| título | {:?} | {:?} | {} |",
                    exp.title,
                    draft.title,
                    if title_ok { "✓" } else { "✕" }
                )
                .unwrap();
                if let Some(n) = exp.sections {
                    writeln!(
                        details,
                        "| seções | {n} | {} | {} |",
                        draft.sections.len(),
                        if n == draft.sections.len() {
                            "✓"
                        } else {
                            "✕"
                        }
                    )
                    .unwrap();
                }
                writeln!(
                    details,
                    "| acordes | {} | {} | {pct:.0}% |",
                    want.join(" "),
                    got.join(" ")
                )
                .unwrap();
                if pct < 90.0 {
                    failures.push(format!("{name}: só {pct:.0}% dos acordes reconhecidos"));
                }
            }
        }
        if exp.kind == "score" {
            let cached = out_dir.join(format!("{name}.mxl"));
            let mxl = if cached.is_file() && !fresh {
                row_time = "(cache)".into();
                Some(std::fs::read(&cached).unwrap())
            } else if let Some(a) = &omr {
                let t = Instant::now();
                let work = std::env::temp_dir().join(format!("mq-corpus-{name}"));
                let _ = std::fs::remove_dir_all(&work);
                std::fs::create_dir_all(&work).unwrap();
                let input = work.join(format!("{name}.pdf"));
                std::fs::copy(&pdf, &input).unwrap();
                let r = a.transcribe(
                    &input,
                    &work.join("out"),
                    info.page_count as u32,
                    Arc::new(AtomicBool::new(false)),
                    |_| {},
                );
                row_time = format!("{:.0} s", t.elapsed().as_secs_f32());
                match r {
                    Ok(bytes) => {
                        std::fs::write(&cached, &bytes).unwrap();
                        Some(bytes)
                    }
                    Err(e) => {
                        failures.push(format!("{name}: OMR falhou: {e}"));
                        None
                    }
                }
            } else {
                eprintln!("{name}: no OMR module, skipping recognition");
                None
            };

            if let Some(bytes) = mxl {
                // Must import like any MusicXML (the player takes it from here).
                let doc = match musicxml::read(&bytes) {
                    Ok(d) => d,
                    Err(e) => {
                        failures.push(format!("{name}: MusicXML inválido: {e}"));
                        continue;
                    }
                };
                // Same repairs as the app's PDF import.
                let (xml, _) = musiquinhas_import::repair::repair_omr(&doc.xml);
                let summary = summarize(&xml).unwrap();
                let checks = compare(exp, &summary);
                let hits = checks.iter().filter(|c| c.ok).count();
                row_score = format!(
                    "{hits}/{} ({:.0}%)",
                    checks.len(),
                    hits as f64 * 100.0 / checks.len() as f64
                );

                if exp.tempo_required {
                    let ok = summary
                        .tempos
                        .first()
                        .is_some_and(|t| Some(*t) == exp.tempo);
                    if !ok {
                        failures.push(format!(
                            "{name}: andamento {:?} não lido (achou {:?}) — verifique eng.traineddata/TESSDATA_PREFIX",
                            exp.tempo, summary.tempos
                        ));
                    }
                }

                writeln!(details, "\n## {name}\n").unwrap();
                if let Some(n) = &exp.notes {
                    writeln!(details, "_{n}_\n").unwrap();
                }
                writeln!(details, "| Item | Esperado | Obtido | |\n|---|---|---|---|").unwrap();
                for c in &checks {
                    writeln!(
                        details,
                        "| {} | {} | {} | {} |",
                        c.name,
                        c.expected,
                        c.got,
                        if c.ok { "✓" } else { "✕" }
                    )
                    .unwrap();
                }
                writeln!(details, "\nNotas reconhecidas: {}.", summary.notes).unwrap();
            }
        }
        writeln!(
            md,
            "| {name} | {} | {} {} | {row_score} | {row_time} | {row_vector} |",
            exp.kind,
            kind_name(class.kind),
            if class_ok { "✓" } else { "✕" },
        )
        .unwrap();
    }
    md.push_str(&details);

    let report = root.join("reports/accuracy.md");
    std::fs::write(&report, &md).unwrap();
    println!("{md}");
    println!("relatório: {}", report.display());
    assert!(failures.is_empty(), "falhas:\n{}", failures.join("\n"));
}

#[test]
fn expectations_are_valid_yaml() {
    let dir = Path::new(ROOT).join("fixtures/expected");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        if e.path().extension().is_some_and(|x| x == "yaml") {
            let y: Expected = serde_yaml::from_str(&std::fs::read_to_string(e.path()).unwrap())
                .unwrap_or_else(|err| panic!("{}: {err}", e.path().display()));
            assert!(["score", "chord_chart", "book"].contains(&y.kind.as_str()));
            n += 1;
        }
    }
    assert_eq!(n, 10, "one expectation file per corpus PDF");
}

/// Vector reading of the MuseScore 4 PDFs (fast, so not ignored): every measure must add
/// up and the structure must match the expectations. Skips without the local corpus.
#[test]
fn vector_reads_notation_program_pdfs() {
    let root = PathBuf::from(ROOT);
    let lib = PdfiumLib::new(root.join("apps/desktop/src-tauri/resources/pdfium"));
    if !lib.is_available() {
        eprintln!("skipping: PDFium missing");
        return;
    }
    let mut ran = 0;
    for name in [
        "the-world-we-knew",
        "binks-sake",
        "lost-woods",
        "gravity-falls",
        "welcome-to-duloc",
    ] {
        let pdf = root.join(format!("fixtures/scores/{name}.pdf"));
        if !pdf.is_file() {
            continue;
        }
        let exp: Expected = serde_yaml::from_str(
            &std::fs::read_to_string(root.join(format!("fixtures/expected/{name}.yaml"))).unwrap(),
        )
        .unwrap();
        let v = musiquinhas_import::vector::convert(&lib, &pdf, None, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(v.report.closed, v.report.measures, "{name}: {:?}", v.report);
        let s = summarize(&v.musicxml).unwrap();
        assert_eq!(Some(s.measures), exp.measures, "{name}: compassos");
        assert_eq!(Some(s.staves), exp.staves, "{name}: pautas");
        assert_eq!(s.keys.first().copied(), exp.key_fifths, "{name}: armadura");
        assert_eq!(
            Some(&s.time_signatures),
            exp.time_signatures.as_ref(),
            "{name}"
        );
        assert_eq!(s.tempos.first().copied(), exp.tempo, "{name}: andamento");
        if let Some(r) = exp.repeats {
            assert_eq!(s.repeats > 0, r, "{name}: ritornelo");
        }
        if let Some(e) = exp.endings {
            assert_eq!(s.endings > 0, e, "{name}: casas");
        }
        if let Some(n) = exp.chord_symbols {
            assert_eq!(s.chord_symbols, n, "{name}: cifras");
        }
        ran += 1;
    }
    eprintln!("{ran} PDFs lidos pelo importador vetorial");
}
