//! Opt-in measurements of the real interactive process through a pseudo-terminal.

use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use portable_pty::{Child, CommandBuilder, PtySize, native_pty_system};

const STARTUP_SAMPLES: usize = 10;
const INPUT_SAMPLES: usize = 30;
const QUIET: Duration = Duration::from_millis(20);
const TIMEOUT: Duration = Duration::from_secs(15);

struct ProbeDirectory(PathBuf);

impl ProbeDirectory {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("storyforge-perf-{}-{nonce}", process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for ProbeDirectory {
    fn drop(&mut self) {
        // Only remove the unique directory this probe created under the temp root.
        let (Ok(root), Ok(path)) = (fs::canonicalize(env::temp_dir()), fs::canonicalize(&self.0))
        else {
            return;
        };
        if path.parent() == Some(root.as_path())
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("storyforge-perf-"))
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn copy_pack(source: &Path, target: &Path) {
    fs::create_dir(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let destination = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_pack(&entry.path(), &destination);
        } else if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), destination).unwrap();
        }
    }
}

struct ChildGuard(Box<dyn Child + Send + Sync>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn wait_for_frame(
    receiver: &mpsc::Receiver<(Instant, Vec<u8>)>,
    anchor: Option<&[u8]>,
) -> (Instant, Vec<u8>) {
    let deadline = Instant::now() + TIMEOUT;
    let mut output = Vec::new();
    let mut last = None;
    loop {
        let anchored =
            anchor.is_none_or(|needle| output.windows(needle.len()).any(|part| part == needle));
        let timeout = if last.is_some() && anchored {
            QUIET.min(deadline.saturating_duration_since(Instant::now()))
        } else {
            deadline.saturating_duration_since(Instant::now())
        };
        match receiver.recv_timeout(timeout) {
            Ok((time, bytes)) => {
                last = Some(time);
                output.extend_from_slice(&bytes);
            }
            Err(mpsc::RecvTimeoutError::Timeout) if last.is_some() && anchored => {
                return (last.unwrap(), output);
            }
            Err(error) => panic!(
                "terminal frame was not received: {error}; output={:?}",
                String::from_utf8_lossy(&output)
            ),
        }
        assert!(Instant::now() < deadline, "terminal frame timed out");
    }
}

fn report(name: &str, samples: &mut [u128], budget_us: u128) {
    samples.sort_unstable();
    let p50 = samples[(samples.len() - 1) / 2];
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    println!("{name}: p50={p50} us, p95={p95} us, budget={budget_us} us");
    assert!(p95 <= budget_us, "{name} exceeded its p95 budget");
}

fn probe(size: PtySize, pack: &Path, directory: &Path, measure_input: bool) -> (u128, Vec<u128>) {
    let pair = native_pty_system().openpty(size).unwrap();
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_storyforge-tui"));
    command.args(["play", "--pack"]);
    command.arg(pack);
    command.env("STORYFORGE_SETTINGS", directory.join("settings.ron"));
    command.env("STORYFORGE_LOG", directory.join("probe.log"));
    let start = Instant::now();
    let mut child = ChildGuard(pair.slave.spawn_command(command).unwrap());
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().unwrap();
    let writer = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
    let reply = Arc::clone(&writer);
    let (sender, receiver) = mpsc::channel();
    let output = thread::spawn(move || {
        let mut buffer = [0; 4096];
        let mut tail = Vec::new();
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            // Answer cursor-position requests even when split across reads.
            tail.extend_from_slice(&buffer[..count]);
            let queries = tail.windows(4).filter(|part| *part == b"\x1b[6n").count();
            for _ in 0..queries {
                let mut writer = reply.lock().unwrap();
                if writer
                    .write_all(b"\x1b[1;1R")
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    return;
                }
            }
            let keep = tail.len().saturating_sub(3);
            tail.drain(..keep);
            if sender
                .send((Instant::now(), buffer[..count].to_vec()))
                .is_err()
            {
                break;
            }
        }
    });
    let (frame_end, _) = wait_for_frame(&receiver, Some(b"Character creation"));
    let startup = frame_end.duration_since(start).as_micros();
    let mut inputs = Vec::new();
    if measure_input {
        let idle = receiver.recv_timeout(Duration::from_millis(200));
        assert!(
            matches!(idle, Err(mpsc::RecvTimeoutError::Timeout)),
            "unexpected terminal output while idle: {idle:?}"
        );
        for index in 0..INPUT_SAMPLES {
            let start = Instant::now();
            let mut writer = writer.lock().unwrap();
            writer
                .write_all(if index % 2 == 0 { b"s" } else { b"w" })
                .unwrap();
            writer.flush().unwrap();
            drop(writer);
            let (frame_end, _) = wait_for_frame(&receiver, None);
            inputs.push(frame_end.duration_since(start).as_micros());
        }
    }
    writer.lock().unwrap().write_all(b"q").unwrap();
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "terminal probe failed to exit");
        thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "terminal probe exited with {status:?}");
    drop(pair.master);
    drop(writer);
    output.join().unwrap();
    for name in [
        ".storyforge-save.ron",
        ".storyforge-save.ron.bak",
        ".storyforge-save.ron.tmp",
    ] {
        let path = pack.join(name);
        if path.exists() {
            fs::remove_file(path).unwrap();
        }
    }
    (startup, inputs)
}

#[test]
#[ignore = "run explicitly in release mode on the target machine"]
fn measure_interactive_terminal_budgets() {
    let directory = ProbeDirectory::new();
    let pack = directory.0.join("pack");
    copy_pack(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo"),
        &pack,
    );
    fs::write(
        directory.0.join("settings.ron"),
        "(reduced_motion:true,instant_text:true)",
    )
    .unwrap();
    for (cols, rows) in [(80, 24), (160, 48)] {
        let mut startups = Vec::new();
        let mut inputs = Vec::new();
        for sample in 0..STARTUP_SAMPLES {
            let size = PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            };
            let (startup, timings) = probe(size, &pack, &directory.0, sample == 0);
            startups.push(startup);
            inputs.extend(timings);
        }
        report(
            &format!("terminal startup {cols}x{rows}"),
            &mut startups,
            500_000,
        );
        report(
            &format!("terminal input to frame {cols}x{rows}"),
            &mut inputs,
            50_000,
        );
    }
}
