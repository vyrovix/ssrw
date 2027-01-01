//! Runs the recorder, which is still the C++ one, as a hidden process. It is
//! told what to do on standard input and reports back through its standard
//! error and its statistics file, so recording works as it does under Qt.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use std::{fs, thread};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum State {
    Idle,
    Ready,
    Recording,
    Paused,
}

pub(crate) enum Message {
    State(State),
    Log(String),
}

pub(crate) struct Recorder {
    child: Child,
    stdin: Option<ChildStdin>,
    messages: Receiver<Message>,
    settings: PathBuf,
    stats: PathBuf,
}

/// A line of the recorder's standard error, without terminal colors.
fn parse(line: &str) -> Message {
    let mut plain = String::new();
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character == '\x1b' {
            characters.by_ref().find(|&c| c == 'm');
        } else {
            plain.push(character);
        }
    }
    let state = plain
        .strip_prefix("[status] ")
        .and_then(|rest| match rest.split(' ').next() {
            Some("Idle") => Some(State::Idle),
            Some("Ready") => Some(State::Ready),
            Some("Recording") => Some(State::Recording),
            Some("Paused") => Some(State::Paused),
            _ => None,
        });
    state.map_or(Message::Log(plain), Message::State)
}

impl Recorder {
    /// Starts a recorder with a copy of the settings, so that it cannot write
    /// over the ones the interface saves.
    pub(crate) fn start(settings: &Path) -> io::Result<Self> {
        let id = std::process::id();
        let copy = settings.with_file_name(format!("recorder-{id}.conf"));
        let stats = settings.with_file_name(format!("recorder-{id}.stats"));
        fs::copy(settings, &copy)?;
        let option = |name: &str, path: &Path| {
            let mut option = std::ffi::OsString::from(name);
            option.push(path);
            option
        };
        let mut child = Command::new(std::env::current_exe()?)
            .arg(option("--settingsfile=", &copy))
            .arg(option("--statsfile=", &stats))
            .args(["--start-hidden", "--no-systray", "--no-redirect-stderr"])
            // The only way to open the recording page without recording. The
            // schedule is turned off again as soon as the page is ready.
            .arg("--activate-schedule")
            .env("SSR_PRINT_STATUS", "1")
            // Already shown when the interface started.
            .env("SSR_NO_PLATFORM_WARNING", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let (sender, messages) = mpsc::channel();
        if let Some(stderr) = child.stderr.take() {
            thread::spawn(move || {
                // Read to the end even if nobody is listening, so that the
                // recorder can always write.
                for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                    sender.send(parse(&String::from_utf8_lossy(&line))).ok();
                }
            });
        }
        Ok(Recorder {
            stdin: child.stdin.take(),
            child,
            messages,
            settings: copy,
            stats,
        })
    }

    pub(crate) fn send(&mut self, command: &str) {
        if let Some(stdin) = &mut self.stdin
            && let Err(error) = writeln!(stdin, "{command}")
        {
            eprintln!("Could not reach the recorder: {error}");
        }
    }

    pub(crate) fn messages(&self) -> Vec<Message> {
        self.messages.try_iter().collect()
    }

    /// The latest statistics, which are only there while the page is open.
    pub(crate) fn statistics(&self) -> HashMap<String, String> {
        fs::read_to_string(&self.stats)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(key, value)| (key.into(), value.into()))
            .collect()
    }

    pub(crate) fn exited(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    /// Waits for the recorder to exit. Without a limit while it may be saving.
    pub(crate) fn wait(&mut self, limit: Option<Duration>) {
        let start = Instant::now();
        while !self.exited() {
            if limit.is_some_and(|limit| start.elapsed() > limit) {
                self.child.kill().ok();
                self.child.wait().ok();
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if !self.exited() {
            // Does nothing if a command to save or cancel was already sent.
            self.send("quit");
            self.wait(Some(Duration::from_secs(10)));
        }
        fs::remove_file(&self.settings).ok();
        fs::remove_file(&self.stats).ok();
    }
}
