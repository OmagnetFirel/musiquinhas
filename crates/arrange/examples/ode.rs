//! Prints every style's harmonizations of "Ode to Joy" (public domain): a quick ear-free
//! check of the harmonizer. `cargo run -p musiquinhas-arrange --example ode`
use musiquinhas_arrange::{harmonize, Bar, Density, Options, Style, Texture};

fn main() {
    const Q: u64 = 480;
    let (c, d, e, f, g) = (60u8, 62, 64, 65, 67);
    let tune: &[(u8, f32)] = &[
        (e, 1.),
        (e, 1.),
        (f, 1.),
        (g, 1.),
        (g, 1.),
        (f, 1.),
        (e, 1.),
        (d, 1.),
        (c, 1.),
        (c, 1.),
        (d, 1.),
        (e, 1.),
        (e, 1.5),
        (d, 0.5),
        (d, 2.),
        (e, 1.),
        (e, 1.),
        (f, 1.),
        (g, 1.),
        (g, 1.),
        (f, 1.),
        (e, 1.),
        (d, 1.),
        (c, 1.),
        (c, 1.),
        (d, 1.),
        (e, 1.),
        (d, 1.5),
        (c, 0.5),
        (c, 2.),
    ];
    let mut t = 0;
    let notes: Vec<(u64, u64, u8)> = tune
        .iter()
        .map(|&(p, q)| {
            let len = (q * Q as f32) as u64;
            t += len;
            (t - len, t, p)
        })
        .collect();
    let bars = (0..8)
        .map(|i| Bar {
            start: i * 4 * Q,
            end: (i + 1) * 4 * Q,
            numerator: 4,
            denominator: 4,
        })
        .collect();
    let tex = Texture::new(&notes, bars, Q as u32);
    for style in [Style::Simple, Style::Popular, Style::Jazz] {
        for density in [Density::Bar, Density::Half] {
            let h = harmonize(
                &tex,
                &Options {
                    style,
                    density,
                    key: None,
                    suggestions: 3,
                },
            );
            for (i, s) in h.suggestions.iter().enumerate() {
                let line: Vec<String> = s
                    .iter()
                    .map(|e| format!("{}@{:.1}", e.symbol, e.start as f32 / (4 * Q) as f32 + 1.0))
                    .collect();
                println!("{style:?}/{density:?} #{}: {}", i + 1, line.join(" "));
            }
        }
    }
}
