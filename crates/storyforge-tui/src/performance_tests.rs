//! Opt-in measurements of the interactive application and save paths.

use std::{fs, hint::black_box, path::Path, time::Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};

use super::{App, backup_path, load_save, save_path, tests::level_up_fixture, ui};

const SAMPLES: usize = 30;

fn measure(name: &str, budget_us: u128, mut sample: impl FnMut()) {
    let mut times = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        sample();
        times.push(start.elapsed().as_micros());
    }
    times.sort_unstable();
    let p50 = times[(SAMPLES - 1) / 2];
    let p95 = times[(SAMPLES * 95).div_ceil(100) - 1];
    println!("{name}: p50={p50} us, p95={p95} us, budget={budget_us} us");
    assert!(p95 <= budget_us, "{name} exceeded its p95 budget");
}

#[test]
#[ignore = "run explicitly in release mode on the target machine"]
fn measure_performance_budgets() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    measure("application load and initialization", 500_000, || {
        let app = App::load_new_pack(&pack).unwrap();
        black_box(&app);
    });

    let (mut app, save_dir) = level_up_fixture(5);
    app.settings.reduced_motion = true;
    app.settings.instant_text = true;
    for (width, height) in [(80, 24), (160, 48)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        measure(&format!("frame {width}x{height}"), 16_000, || {
            terminal.draw(|frame| ui::render(frame, &app)).unwrap();
        });
        let mut open = app.character_open;
        measure(&format!("input to frame {width}x{height}"), 50_000, || {
            let key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE);
            app.handle_event(&Event::Key(key));
            app.sync_scene_reveal();
            open = !open;
            assert_eq!(app.character_open, open);
            terminal.draw(|frame| ui::render(frame, &app)).unwrap();
        });
    }

    measure("save with recovery", 100_000, || {
        app.persist_save().unwrap();
    });
    let campaign = app.campaign.as_ref().unwrap();
    measure("load and decode save", 250_000, || {
        let save = load_save(campaign).unwrap();
        assert!(save.envelope.is_some());
        black_box(save);
    });

    let path = save_path(campaign);
    fs::remove_file(backup_path(&path)).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(save_dir).unwrap();
}
