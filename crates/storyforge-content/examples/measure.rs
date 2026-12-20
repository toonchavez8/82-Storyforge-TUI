//! Measures campaign loading and validation without changing the pack.

use std::{hint::black_box, path::PathBuf, time::Instant};

use storyforge_content::{Severity, load_campaign, validate_campaign};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pack = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("pass a campaign directory as the first argument")?;
    let mut loads = Vec::new();
    let mut validations = Vec::new();
    for _ in 0..30 {
        let start = Instant::now();
        let campaign = load_campaign(black_box(&pack))?;
        loads.push(start.elapsed().as_micros());
        let start = Instant::now();
        let diagnostics = validate_campaign(black_box(&campaign));
        validations.push(start.elapsed().as_micros());
        if diagnostics
            .iter()
            .any(|item| item.severity == Severity::Error)
        {
            return Err("campaign validation failed".into());
        }
        black_box(diagnostics);
    }
    for (name, mut samples) in [("load", loads), ("validate", validations)] {
        samples.sort_unstable();
        println!("{name}: p50={} us, p95={} us", samples[14], samples[28]);
    }
    Ok(())
}
