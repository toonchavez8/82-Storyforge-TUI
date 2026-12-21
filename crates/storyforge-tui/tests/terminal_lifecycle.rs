//! Verifies terminal restoration in an isolated pseudo-terminal.

use std::{
    env,
    io::{Read, Write},
    panic, process,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

#[path = "../src/diagnostics.rs"]
mod diagnostics;
#[path = "../src/terminal.rs"]
mod terminal;

// This probe runs in a child process so its panic hook and terminal state are
// isolated from the test runner and from other tests.
#[test]
#[ignore = "run by terminal_restores_on_normal_and_panic_exits"]
fn terminal_probe() {
    let mode = env::var("STORYFORGE_TERMINAL_PROBE").expect("probe mode");
    diagnostics::initialize().expect("initialize diagnostic logging");
    assert!(!crossterm::terminal::is_raw_mode_enabled().unwrap());
    let result = panic::catch_unwind(|| {
        terminal::run(|terminal| {
            assert!(crossterm::terminal::is_raw_mode_enabled().unwrap());
            terminal.draw(|_| {}).expect("draw a frame");
            assert_ne!(mode, "panic", "intentional terminal probe panic");
        });
    });
    assert_eq!(result.is_err(), mode == "panic");
    assert!(!crossterm::terminal::is_raw_mode_enabled().unwrap());
    println!("TERMINAL_RESTORED_{mode}");
}

#[test]
fn terminal_restores_on_normal_and_panic_exits() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let log = env::temp_dir().join(format!(
        "storyforge-terminal-probe-{}-{unique}.log",
        process::id()
    ));
    for mode in ["normal", "panic"] {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("open a pseudo-terminal");
        let mut command = CommandBuilder::new(env::current_exe().unwrap());
        command.args(["--exact", "terminal_probe", "--ignored", "--nocapture"]);
        command.env("STORYFORGE_TERMINAL_PROBE", mode);
        command.env("STORYFORGE_LOG", &log);
        let mut child = pair
            .slave
            .spawn_command(command)
            .expect("spawn terminal probe");
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .expect("read terminal output");
        let mut writer = pair.master.take_writer().expect("write terminal replies");
        let captured = Arc::new(Mutex::new(Vec::new()));
        let reader_capture = Arc::clone(&captured);
        let output = thread::spawn(move || {
            let mut buffer = [0; 4096];
            let mut answered_queries = 0;
            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                let mut captured = reader_capture.lock().unwrap();
                captured.extend_from_slice(&buffer[..count]);
                // Ratatui asks for the cursor position when constructing its terminal.
                let queries = captured
                    .windows(4)
                    .filter(|window| *window == b"\x1b[6n")
                    .count();
                for _ in answered_queries..queries {
                    if writer
                        .write_all(b"\x1b[1;1R")
                        .and_then(|()| writer.flush())
                        .is_err()
                    {
                        return;
                    }
                }
                answered_queries = queries;
            }
        });
        let deadline = Instant::now() + Duration::from_secs(15);
        let status = loop {
            if let Some(status) = child.try_wait().expect("poll terminal probe") {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let output = String::from_utf8_lossy(&captured.lock().unwrap()).into_owned();
                panic!("terminal probe timed out in {mode} mode: {output:?}");
            }
            thread::sleep(Duration::from_millis(20));
        };
        drop(pair.master);
        output.join().unwrap();
        let output = String::from_utf8_lossy(&captured.lock().unwrap()).into_owned();
        assert!(status.success(), "{mode} probe failed: {output:?}");
        let entered = output.find("\x1b[?1049h").expect("enter alternate screen");
        let left = output.find("\x1b[?1049l").expect("leave alternate screen");
        let restored = output
            .find(&format!("TERMINAL_RESTORED_{mode}"))
            .expect("restored marker");
        assert!(entered < left && left < restored, "{output:?}");
    }
    let log_contents = std::fs::read_to_string(&log).expect("read panic diagnostics");
    assert!(log_contents.contains("application panic"));
    let _ = std::fs::remove_file(log);
}
