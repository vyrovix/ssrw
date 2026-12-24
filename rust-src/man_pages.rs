//! Manual pages for the installed programs, rendered at install time.
//!
//! Inside text, `*word*` is printed bold and `_word_` underlined.

use Block::{Break, Item, Paths, Section, Synopsis, Text};

pub enum Block {
    Section(&'static str),
    Text(&'static str),
    /// Command name and its arguments.
    Synopsis(&'static str, &'static str),
    /// An option or command, followed by its description.
    Item(&'static str, &'static str),
    /// A heading followed by an indented list of paths.
    Paths(&'static str, &'static [&'static str]),
    Break,
}

pub struct Page {
    name: &'static str,
    date: &'static str,
    blocks: &'static [Block],
}

pub const PAGES: &[Page] = &[SIMPLESCREENRECORDER, SSR_GLINJECT];

/// Escapes plain text for the man macros and applies the bold/underline markers.
///
/// Markers only count at word boundaries, so names such as `DATE_TIME` are
/// left alone.
fn markup(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut output = String::new();
    let mut open = None;
    for (index, &character) in characters.iter().enumerate() {
        let previous = index.checked_sub(1).map(|i| characters[i]);
        let next = characters.get(index + 1).copied();
        match character {
            '*' | '_' if open.is_none() && !previous.is_some_and(char::is_alphanumeric) => {
                open = Some(character);
                output.push_str(if character == '*' { r"\fB" } else { r"\fI" });
            }
            '*' | '_' if open == Some(character) && !next.is_some_and(char::is_alphanumeric) => {
                open = None;
                output.push_str(r"\fR");
            }
            '-' => output.push_str(r"\-"),
            '\\' => output.push_str(r"\e"),
            _ => output.push(character),
        }
    }
    // A leading period or apostrophe would be read as a request.
    if output.starts_with(['.', '\'']) {
        output.insert_str(0, r"\&");
    }
    output
}

impl Page {
    pub fn file_name(&self) -> String {
        format!("{}.1", self.name)
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!(
            r#".TH "{}" "1" "{}" "SimpleScreenRecorder" "SimpleScreenRecorder Manual""#,
            self.name.to_uppercase(),
            self.date
        )];
        for block in self.blocks {
            match block {
                Section(title) => lines.push(format!(r#".SH "{title}""#)),
                Text(text) => lines.push(markup(text)),
                Synopsis(command, arguments) => {
                    lines.push(format!(".B {}", markup(command)));
                    lines.push(markup(arguments));
                }
                Item(tag, description) => {
                    lines.extend([".TP".into(), markup(tag), markup(description)]);
                }
                Paths(heading, paths) => {
                    lines.extend([".PP".into(), markup(heading), ".RS".into()]);
                    for (index, path) in paths.iter().enumerate() {
                        if index > 0 {
                            lines.push(".br".into());
                        }
                        lines.push(markup(path));
                    }
                    lines.push(".RE".into());
                }
                Break => lines.push(".br".into()),
            }
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

const SIMPLESCREENRECORDER: Page = Page {
    name: "simplescreenrecorder",
    date: "May 2020",
    blocks: &[
        Section(r"NAME"),
        Text(
            r"simplescreenrecorder - A feature-rich screen recorder that supports X11 and OpenGL.",
        ),
        Section(r"SYNOPSIS"),
        Synopsis(r"simplescreenrecorder", r"[_OPTIONS_]"),
        Section(r"DESCRIPTION"),
        Text(
            r"SimpleScreenRecorder is a feature-rich screen recorder that supports X11 and OpenGL. It has a Qt-based graphical user interface. It can record the entire screen or part of it, or record OpenGL applications directly. The recording can be paused and resumed at any time. Many different file formats and codecs are supported.",
        ),
        Section(r"OPTIONS"),
        Item(r"*--help*", r"Show this help message."),
        Item(r"*--version*", r"Show version information."),
        Item(
            r"*--settingsfile*=_FILE_",
            r"Load and save program settings to _FILE_. If omitted, _~/.ssr/settings.conf_ is used.",
        ),
        Item(
            r"*--logfile*[=_FILE_]",
            r"Write log messages to _FILE_. If _FILE_ is omitted, _~/.ssr/log-DATE_TIME.txt_ is used.",
        ),
        Item(
            r"*--statsfile*[=_FILE_]",
            r"Write recording statistics to _FILE_. If _FILE_ is omitted, _/dev/shm/simplescreenrecorder-stats-PID_ is used. It will be updated continuously and deleted when the recording page is closed.",
        ),
        Item(r"*--no-systray*", r"Don't show the system tray icon."),
        Item(
            r"*--start-hidden*",
            r"Start the application in hidden form.",
        ),
        Item(r"*--start-recording*", r"Start the recording immediately."),
        Item(
            r"*--activate-schedule*",
            r"Activate the recording schedule immediately.",
        ),
        Item(
            r"*--syncdiagram*",
            r"Show synchronization diagram (for debugging).",
        ),
        Item(r"*--benchmark*", r"Run the internal benchmark."),
        Section(r"COMMANDS ACCEPTED THROUGH STDIN"),
        Item(r"*record-start*", r"Start the recording."),
        Item(r"*record-pause*", r"Pause the recording."),
        Item(
            r"*record-cancel*",
            r"Cancel the recording and delete the output file.",
        ),
        Item(
            r"*record-save*",
            r"Finish the recording and save the output file.",
        ),
        Item(r"*schedule-activate*", r"Activate the recording schedule."),
        Item(
            r"*schedule-deactivate*",
            r"Deactivate the recording schedule.",
        ),
        Item(r"*window-show*", r"Show the application window."),
        Item(r"*window-hide*", r"Hide the application window."),
        Item(r"*quit*", r"Quit the application."),
        Section(r"FILE LOCATIONS"),
        Text(r"The files used by SimpleScreenRecorder can be found in the following locations:"),
        Paths(r"Settings:", &[r"~/.ssr/settings.conf"]),
        Paths(r"Logs:", &[r"~/.ssr/logs/"]),
        Paths(
            r"Input profiles:",
            &[
                r"/usr/share/simplescreenrecorder/input-profiles/",
                r"~/.ssr/input-profiles/",
            ],
        ),
        Paths(
            r"Output profiles:",
            &[
                r"/usr/share/simplescreenrecorder/output-profiles/",
                r"~/.ssr/output-profiles/",
            ],
        ),
        Paths(
            r"Translations:",
            &[r"/usr/share/simplescreenrecorder/translations/"],
        ),
        Section(r"SEE ALSO"),
        Text(r"More documentation can be found at:"),
        Break,
        Text(r"https://www.maartenbaert.be/simplescreenrecorder/"),
    ],
};

const SSR_GLINJECT: Page = Page {
    name: "ssr-glinject",
    date: "March 2015",
    blocks: &[
        Section(r"NAME"),
        Text(
            r"ssr-glinject - Run a command while injecting the SimpleScreenRecorder GLInject library.",
        ),
        Section(r"SYNOPSIS"),
        Synopsis(r"ssr-glinject", r"[_OPTIONS_] [_--_] _COMMAND_"),
        Section(r"DESCRIPTION"),
        Text(
            r"This script uses LD_PRELOAD to inject the GLInject library into the given command, so that SimpleScreenRecorder can record it. It should be safe to use this on all applications (including command-line programs and shell scripts). If the program doesn't use OpenGL, it should have no effect. If you find a program that crashes or behaves incorrectly when GLInject is used, please submit a bug report.",
        ),
        Section(r"OPTIONS"),
        Item(r"*--help*", r"Show help message."),
        Item(
            r"*--glx-debug*",
            r"Enables GLX debugging. This may reduce the performance and print lots of error messages, but it is useful to track down bugs.",
        ),
        Item(
            r"*--relax-permissions*",
            r"Uses mode 666 instead of 600 for shared memory, so that other users can record the stream. This is insecure and should not be used on a computer that can be accessed by other users that you don't trust.",
        ),
        Item(
            r"*--channel*=_CHANNEL_",
            r"Channel name to use. The default is 'channel-USERNAME'.",
        ),
        Section(r"SEE ALSO"),
        Text(r"More documentation can be found at:"),
        Break,
        Text(r"https://www.maartenbaert.be/simplescreenrecorder/"),
    ],
};
