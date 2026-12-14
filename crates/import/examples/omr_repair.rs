//! Applies the OMR repairs to a MusicXML/MXL file and writes the result next to it.
//! Diagnostic for recognition problems.
//!
//!   cargo run -p musiquinhas-import --example omr_repair -- <file> [out.musicxml]

fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("arquivo de entrada");
    let doc =
        musiquinhas_import::musicxml::read(&std::fs::read(&input).expect("ler")).expect("MusicXML");
    let (xml, repairs) = musiquinhas_import::repair::repair_omr(&doc.xml);
    println!("{repairs:?}");
    let out = args
        .next()
        .unwrap_or_else(|| format!("{input}.repaired.musicxml"));
    std::fs::write(&out, xml).expect("gravar");
    println!("→ {out}");
}
