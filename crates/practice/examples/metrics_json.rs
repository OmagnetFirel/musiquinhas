//! Prints the metrics of the simulated history as JSON (for checking the charts in a
//! browser without the app backend): `cargo run -p musiquinhas-practice --example metrics_json`.

use chrono::Utc;
use musiquinhas_practice::metrics::{overview, score_metrics};
use musiquinhas_practice::seed::{simulated_sessions, SeedScore};

fn main() {
    let scores: Vec<SeedScore> = [
        ("Bella Ciao", 120, 32),
        ("Asa Branca", 92, 24),
        ("Ode", 100, 16),
    ]
    .iter()
    .map(|(t, bpm, m)| SeedScore {
        id: uuid::Uuid::now_v7(),
        title: (*t).into(),
        target_bpm: *bpm,
        measures: *m,
    })
    .collect();
    let now = Utc::now();
    let sessions = simulated_sessions(&scores, now, -180, 42);
    let out = serde_json::json!({
        "titles": scores.iter().map(|s| (s.id.to_string(), s.title.clone())).collect::<Vec<_>>(),
        "overview": overview(&sessions, now, -180),
        "score": score_metrics(&sessions, scores[0].id, -180),
    });
    println!("{out}");
}
