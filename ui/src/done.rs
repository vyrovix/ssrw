//! The page shown after saving, ported from `src/GUI/PageDone.cpp`.

use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{ClickEvent, Context, EventEmitter, Window, div, prelude::*};

use crate::common::{button, footer_button, launch, page, scroll_body};

const DONE: &str = "The recording has been saved. You can edit the video now, or re-encode it with better settings to make the file smaller (the default settings are optimized for quality and speed, not file size).";

/// "Back to the start screen" was pressed.
pub(crate) struct Restart;

impl EventEmitter<Restart> for DonePage {}

#[derive(Default)]
pub(crate) struct DonePage {
    file: PathBuf,
}

/// The directory a file is in.
fn folder(file: &Path) -> &Path {
    file.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

impl DonePage {
    /// Takes the file that has just been saved.
    pub(crate) fn set_file(&mut self, file: String, cx: &mut Context<Self>) {
        self.file = file.into();
        cx.notify();
    }

    fn open_folder(&self) {
        if let Err(error) = launch(Command::new("xdg-open").arg(folder(&self.file))) {
            eprintln!("Could not open the folder: {error}");
        }
    }
}

impl Render for DonePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = button("open-folder", "Open folder")
            .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.open_folder()));
        let contents = scroll_body("done")
            .child(div().flex_shrink_0().child(DONE))
            .child(div().flex().child(open));
        let back = footer_button("start", "Back to the start screen")
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Restart)));
        page(window, "SimpleScreenRecorder".into(), contents, back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_file_name_is_in_the_current_directory() {
        assert_eq!(folder(Path::new("video.mkv")), Path::new("."));
        assert_eq!(folder(Path::new("/tmp/video.mkv")), Path::new("/tmp"));
    }
}
