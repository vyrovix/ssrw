//! Reading and writing the settings files.

use std::path::Path;
use std::{fs, io};

/// The settings files of the Qt interface (`QSettings` in INI format). Lines
/// that are not changed are kept as they are.
#[derive(Clone, Default)]
pub(crate) struct Settings {
    lines: Vec<String>,
}

impl Settings {
    pub(crate) fn parse(text: &str) -> Self {
        Settings {
            lines: text.lines().map(String::from).collect(),
        }
    }

    /// A missing file is empty. Other errors are returned, so that settings
    /// which could not be read are never overwritten.
    pub(crate) fn load(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Changes some of the settings in a file and keeps the rest.
    pub(crate) fn update(path: &Path, change: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut settings = Self::load(path)?;
        change(&mut settings);
        settings.save(path)
    }

    /// Replaces the file in one step, so that it cannot be left half written.
    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("conf.new");
        fs::write(&temporary, self.text())?;
        fs::rename(temporary, path)
    }

    pub(crate) fn text(&self) -> String {
        self.lines.join("\n") + "\n"
    }

    /// The line holding `section/key`, or where it would go.
    fn find(&self, name: &str) -> (Option<usize>, Option<usize>) {
        let (section, key) = name.split_once('/').unwrap_or(("General", name));
        let header = format!("[{section}]");
        let Some(start) = self.lines.iter().position(|line| *line == header) else {
            return (None, None);
        };
        let line = self.lines[start + 1..]
            .iter()
            .take_while(|line| !line.starts_with('['))
            .position(|line| line.split_once('=').is_some_and(|(k, _)| k == key));
        (Some(start), line.map(|offset| start + 1 + offset))
    }

    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let line = &self.lines[self.find(name).1?];
        line.split_once('=').map(|(_, value)| unescape(value))
    }

    pub(crate) fn string(&self, name: &str, default: &str) -> String {
        self.get(name).unwrap_or_else(|| default.into())
    }

    pub(crate) fn flag(&self, name: &str, default: bool) -> bool {
        self.get(name).map_or(default, |value| value == "true")
    }

    pub(crate) fn number(&self, name: &str, default: u32) -> u32 {
        self.get(name)
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    }

    pub(crate) fn set(&mut self, name: &str, value: impl ToString) {
        let (section, key) = name.split_once('/').unwrap_or(("General", name));
        let entry = format!("{key}={}", escape(&value.to_string()));
        match self.find(name) {
            (_, Some(line)) => self.lines[line] = entry,
            (Some(start), None) => self.lines.insert(start + 1, entry),
            (None, None) => self.lines.extend([format!("[{section}]"), entry]),
        }
    }
}

/// Writes a value the way `QSettings` does, readable by Qt 5 and Qt 6.
fn escape(value: &str) -> String {
    let quote = value.contains([';', ',', '=']) || value.starts_with(' ') || value.ends_with(' ');
    let mut result = String::new();
    if value.starts_with('@') {
        result.push('@');
    }
    let mut after_hex = false;
    for unit in value.encode_utf16() {
        let character = char::from_u32(u32::from(unit)).filter(char::is_ascii);
        match character {
            Some('"') => result.push_str("\\\""),
            Some('\\') => result.push_str("\\\\"),
            Some('\n') => result.push_str("\\n"),
            Some('\r') => result.push_str("\\r"),
            Some('\t') => result.push_str("\\t"),
            // A hex digit here would be read as part of the previous escape.
            Some(c) if !c.is_control() && !(after_hex && c.is_ascii_hexdigit()) => result.push(c),
            _ => {
                result.push_str(&format!("\\x{unit:x}"));
                after_hex = true;
                continue;
            }
        }
        after_hex = false;
    }
    if quote {
        format!("\"{result}\"")
    } else {
        result
    }
}

fn unescape(value: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut characters = value.chars().peekable();
    while let Some(mut character) = characters.next() {
        if character == '"' {
            continue;
        }
        if character == '\\' {
            match characters.next() {
                Some('n') => character = '\n',
                Some('r') => character = '\r',
                Some('t') => character = '\t',
                Some('x') => {
                    let mut unit = 0u32;
                    while let Some(digit) = characters.peek().and_then(|c| c.to_digit(16)) {
                        unit = (unit * 16 + digit) & 0xffff;
                        characters.next();
                    }
                    units.push(unit as u16);
                    continue;
                }
                Some(other) => character = other,
                None => break,
            }
        }
        units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
    }
    let text = String::from_utf16_lossy(&units);
    match text.strip_prefix("@@") {
        Some(rest) => format!("@{rest}"),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_survive_the_settings_format() {
        for value in ["plain", "a,b=c;d", " spaced ", "@at", "é1 \"q\" \\ \n", "🎥f"] {
            let mut settings = Settings::default();
            settings.set("output/file", value);
            assert_eq!(settings.get("output/file").as_deref(), Some(value));
        }
    }
}
