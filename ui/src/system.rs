//! What the system offers: audio sources, codecs and containers. The Qt pages
//! ask the libraries; these ask their command line tools, and give empty lists
//! when a tool is missing.

use std::process::Command;

fn run(program: &str, arguments: &[&str]) -> String {
    Command::new(program)
        .args(arguments)
        // The output is parsed, so it must not be translated.
        .env("LC_ALL", "C")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

/// A recording source: the name that is saved and a description.
pub(crate) struct Source {
    pub name: String,
    pub description: String,
}

pub(crate) fn pulseaudio_sources() -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for line in run("pactl", &["list", "sources"]).lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix("Name: ") {
            sources.push(Source {
                name: name.into(),
                description: name.into(),
            });
        } else if let Some(description) = line.strip_prefix("Description: ") {
            if let Some(source) = sources.last_mut() {
                source.description = description.into();
            }
        }
    }
    sources
}

pub(crate) fn alsa_sources() -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    for line in run("arecord", &["-L"]).lines() {
        if !line.starts_with(char::is_whitespace) {
            sources.push(Source {
                name: line.into(),
                description: String::new(),
            });
        } else if let Some(source) = sources.last_mut() {
            if source.description.is_empty() {
                source.description = line.trim().into();
            }
        }
    }
    for source in &mut sources {
        source.description = format!("[{}] {}", source.name, source.description);
    }
    sources
}

/// The names in the tables printed by `ffmpeg -encoders` and `-muxers`, which
/// start after a line of dashes.
fn table(option: &str) -> Vec<(String, String)> {
    run("ffmpeg", &["-hide_banner", option])
        .lines()
        .skip_while(|line| !line.trim().starts_with("--"))
        .skip(1)
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let flags = words.next()?;
            // Newer versions mark devices with a separate "d".
            let name = words.find(|word| *word != "d")?;
            Some((flags.to_string(), name.to_string()))
        })
        .collect()
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

/// The video and audio encoders.
pub(crate) fn encoders() -> (Vec<String>, Vec<String>) {
    let all = table("-encoders");
    let of = |kind: char| {
        sorted(
            all.iter()
                .filter(|(flags, _)| flags.starts_with(kind))
                .map(|(_, name)| name.clone())
                .collect(),
        )
    };
    (of('V'), of('A'))
}

pub(crate) fn muxers() -> Vec<String> {
    sorted(table("-muxers").into_iter().map(|(_, name)| name).collect())
}

/// The file extensions of a container.
pub(crate) fn extensions(muxer: &str) -> Vec<String> {
    run("ffmpeg", &["-hide_banner", "-h", &format!("muxer={muxer}")])
        .lines()
        .find_map(|line| line.trim().strip_prefix("Common extensions: "))
        .map(|list| {
            list.trim_end_matches('.')
                .split(',')
                .map(|extension| extension.trim().to_string())
                .collect()
        })
        .unwrap_or_default()
}
