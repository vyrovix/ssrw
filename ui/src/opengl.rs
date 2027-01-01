//! The OpenGL settings dialog, ported from `src/GUI/DialogGLInject.cpp`.

use std::process::Command;

use gpui::{App, ClickEvent, Context, Entity, WeakEntity, Window, div, prelude::*, px, size};

use crate::common::{
    FOOTER_HEIGHT, TextField, Tip, button, checkbox, group, labelled, page, scroll_body,
    window_options,
};
use crate::input::InputPage;

const FLAGS: [(&str, &str, &str); 3] = [
    (
        "input/glinject_relax_permissions",
        "Relax shared memory permissions (insecure)",
        "Lets other users on this machine attach to the shared memory used to talk to the OpenGL program, and so see or change\nwhat you are recording. Only enable this to record a program that runs as a different user.",
    ),
    (
        "input/glinject_auto_launch",
        "Launch automatically",
        "Launch the application once you go to the recording page.",
    ),
    (
        "input/glinject_limit_fps",
        "Limit application frame rate",
        "Slows the application down so that its frame rate doesn't become higher than the recording frame rate.",
    ),
];
const TEXTS: [(&str, &str, &str); 3] = [
    (
        "input/glinject_channel",
        "Channel name:",
        "Only needed to record several applications at once. Empty means 'channel-YOURUSERNAME'.",
    ),
    (
        "input/glinject_command",
        "Command:",
        "This command starts the program that should be recorded.",
    ),
    (
        "input/glinject_working_directory",
        "Working directory:",
        "Where the command is run. Empty leaves it unchanged.",
    ),
];
const WARNING: &str = "Warning: OpenGL recording works by injecting a library into the program that will be recorded. A game that looks for hacking attempts may consider this a hack and ban you, so make sure it won't before you try. It is also experimental and may crash the program, so back up anything you are worried about losing.";

struct OpenGlDialog {
    owner: WeakEntity<InputPage>,
    flags: [bool; 3],
    texts: [Entity<TextField>; 3],
}

impl OpenGlDialog {
    fn values(&self, cx: &App) -> Vec<(&'static str, String)> {
        let texts = TEXTS
            .iter()
            .zip(&self.texts)
            .map(|(text, field)| (text.0, field.read(cx).text().to_string()));
        let flags = FLAGS
            .iter()
            .zip(self.flags)
            .map(|(flag, on)| (flag.0, on.to_string()));
        texts.chain(flags).collect()
    }

    /// Starts the program the way the recorder does.
    fn launch(&self, cx: &App) {
        let text = |i: usize| self.texts[i].read(cx).text().to_string();
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(text(1))
            .env("LD_PRELOAD", "libssr-glinject.so")
            .env("SSR_CHANNEL", text(0));
        if self.flags[0] {
            command.env("SSR_STREAM_RELAX_PERMISSIONS", "1");
        }
        if !text(2).is_empty() {
            command.current_dir(text(2));
        }
        match command.spawn() {
            // Waited for, so that it does not linger once it exits.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(error) => eprintln!("The application could not be launched: {error}"),
        }
    }

    fn flag(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        checkbox(FLAGS[i].0, FLAGS[i].1, self.flags[i])
            .tip(FLAGS[i].2)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.flags[i] = !this.flags[i];
                cx.notify();
            }))
    }
}

impl Render for OpenGlDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = |i: usize| {
            labelled(TEXTS[i].1, self.texts[i].clone())
        };
        let (channel, command, directory) = (text(0), text(1), text(2));
        let contents = scroll_body("opengl")
            .child(div().flex_shrink_0().child(WARNING))
            .child(group("Choose channel").child(channel).child(self.flag(0, cx)))
            .child(
                group("Launch application")
                    .child(command)
                    .child(directory)
                    .child(self.flag(1, cx))
                    .child(div().flex().child(button("launch", "Launch now").on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.launch(cx)),
                    ))),
            )
            .child(group("Stream settings").child(self.flag(2, cx)));
        let close = button("close", "Close")
            .h(px(FOOTER_HEIGHT))
            .my_0()
            .on_click(|_, window, _| window.remove_window());
        page(window, "OpenGL Settings".into(), contents, close)
    }
}

/// Opens the dialog. The values are handed back however it is closed.
pub(crate) fn open(
    owner: WeakEntity<InputPage>,
    values: Vec<(&'static str, String)>,
    cx: &mut App,
) {
    let window_size = size(px(520.), px(600.));
    let options = window_options("OpenGL Settings".into(), window_size, window_size, cx);
    cx.open_window(options, move |_, cx| {
        cx.new(|cx| {
            let get = |key: &str| {
                values
                    .iter()
                    .find(|value| value.0 == key)
                    .map_or("", |value| value.1.as_str())
            };
            let texts = TEXTS.map(|(key, _, tip)| {
                let field = cx.new(|cx| TextField::new(key, None, Some(tip), cx));
                field.update(cx, |field, cx| field.set_text(get(key), cx));
                field
            });
            cx.on_release(|this: &mut OpenGlDialog, cx| {
                let values = this.values(cx);
                this.owner
                    .update(cx, |input, _| input.set_glinject(values))
                    .ok();
            })
            .detach();
            OpenGlDialog {
                owner,
                flags: FLAGS.map(|flag| get(flag.0) == "true"),
                texts,
            }
        })
    })
    .detach_and_log_err(cx);
}
