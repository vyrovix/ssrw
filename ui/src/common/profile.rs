//! Choosing, saving and deleting profiles.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{App, ClickEvent, Context, Entity, EventEmitter, PromptLevel, Window, div, prelude::*};

use super::controls::button;
use super::dropdown::{Dropdown, Picked};
use super::layout::{group, row};
use super::settings::Settings;
use super::text_field::TextField;
use super::tooltip::Tip;

/// What a [`ProfileBox`] asks its page to do.
pub(crate) enum ProfileEvent {
    /// Fill the page from these settings.
    Load(Settings),
    /// Write the page's settings to this file.
    Save(PathBuf),
}

struct Profile {
    /// Percent encoded, as in the file name.
    name: String,
    can_delete: bool,
}

/// The row for choosing, saving and deleting profiles.
pub(crate) struct ProfileBox {
    title: &'static str,
    user_dir: PathBuf,
    system_dir: PathBuf,
    profiles: Vec<Profile>,
    list: Entity<Dropdown>,
    name: Entity<TextField>,
    naming: bool,
}

impl EventEmitter<ProfileEvent> for ProfileBox {}

impl ProfileBox {
    pub(crate) fn new(
        title: &'static str,
        kind: &str,
        settings: &Path,
        cx: &mut Context<Self>,
    ) -> Self {
        let system = option_env!("SSR_SYSTEM_DIR").unwrap_or("/usr/share/simplescreenrecorder");
        let list = cx.new(|_| Dropdown::new("profiles", Vec::new(), None));
        cx.subscribe(&list, |this, _, _: &Picked, cx| this.load_selected(cx))
            .detach();
        let name = cx.new(|cx| TextField::new("profile-name", None, None, cx));
        let mut this = ProfileBox {
            title,
            user_dir: settings.with_file_name(kind),
            system_dir: Path::new(system).join(kind),
            profiles: Vec::new(),
            list,
            name,
            naming: false,
        };
        this.refresh("", cx);
        this
    }

    /// The name of the chosen profile, empty for none.
    pub(crate) fn selected_name(&self, cx: &App) -> String {
        self.selected(cx)
            .map_or_else(String::new, |profile| profile.name.clone())
    }

    fn selected(&self, cx: &App) -> Option<&Profile> {
        let index = self.list.read(cx).selected().checked_sub(1)?;
        self.profiles.get(index)
    }

    /// Reads the list of profiles again and chooses `name`.
    pub(crate) fn refresh(&mut self, name: &str, cx: &mut Context<Self>) {
        self.profiles.clear();
        for (dir, can_delete) in [(&self.system_dir, false), (&self.user_dir, true)] {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "conf") {
                    continue;
                }
                let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                match self.profiles.iter_mut().find(|p| p.name == name) {
                    Some(profile) => profile.can_delete |= can_delete,
                    None => self.profiles.push(Profile {
                        name: name.into(),
                        can_delete,
                    }),
                }
            }
        }
        self.profiles.sort_by(|a, b| a.name.cmp(&b.name));
        let mut items = vec!["(none)".to_string()];
        items.extend(self.profiles.iter().map(|p| percent_decode(&p.name)));
        let index = self.profiles.iter().position(|p| p.name == name);
        self.list.update(cx, |list, cx| {
            list.set_items(items, cx);
            list.select(index.map_or(0, |i| i + 1), cx);
        });
        cx.notify();
    }

    fn file(&self, name: &str) -> PathBuf {
        self.user_dir.join(format!("{name}.conf"))
    }

    fn load_selected(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let name = self.selected_name(cx);
        if name.is_empty() {
            return;
        }
        let mut path = self.file(&name);
        if !path.exists() {
            path = self.system_dir.join(format!("{name}.conf"));
        }
        match fs::read_to_string(&path) {
            Ok(text) => cx.emit(ProfileEvent::Load(Settings::parse(&text))),
            Err(error) => eprintln!("Can't load profile: {error}"),
        }
    }

    /// Asks before running `action`.
    fn confirm(
        &mut self,
        question: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let answer = window.prompt(PromptLevel::Warning, question, None, &["Yes", "No"], cx);
        cx.spawn(async move |this, cx| {
            if let Ok(0) = answer.await {
                this.update(cx, action).ok();
            }
        })
        .detach();
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = percent_encode(self.name.read(cx).text());
        if name.is_empty() {
            return;
        }
        self.naming = false;
        cx.notify();
        let path = self.file(&name);
        if path.exists() {
            self.confirm(
                "A profile with the same name already exists. Are you sure that you want to replace it?",
                window,
                cx,
                move |_, cx| cx.emit(ProfileEvent::Save(path)),
            );
        } else {
            cx.emit(ProfileEvent::Save(path));
        }
    }
}

impl Render for ProfileBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.selected(cx).map(|p| p.can_delete);
        let save = button("save", "Save")
            .tip("Save the current settings to this profile.")
            .when(chosen.is_none(), |el| el.opacity(0.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let name = this.selected_name(cx);
                if name.is_empty() {
                    return;
                }
                let path = this.file(&name);
                this.confirm(
                    "Are you sure that you want to overwrite this profile?",
                    window,
                    cx,
                    move |_, cx| cx.emit(ProfileEvent::Save(path)),
                );
            }));
        let new = button("new", "New")
            .tip("Create a new profile with the current settings.")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.naming = true;
                this.name.update(cx, |name, cx| name.set_text("", cx));
                cx.notify();
            }));
        let delete = button("delete", "Delete")
            .tip("Delete this profile.")
            .when(chosen != Some(true), |el| el.opacity(0.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if !this.selected(cx).is_some_and(|p| p.can_delete) {
                    return;
                }
                let path = this.file(&this.selected_name(cx));
                this.confirm(
                    "Are you sure that you want to delete this profile?",
                    window,
                    cx,
                    move |this, cx| {
                        if let Err(error) = fs::remove_file(path) {
                            eprintln!("Can't delete profile: {error}");
                        }
                        this.refresh("", cx);
                    },
                );
            }));
        let controls = if self.naming {
            row()
                .child("New name:")
                .child(div().flex_1().min_w_0().child(self.name.clone()))
                .child(button("create", "OK").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.create(window, cx)),
                ))
                .child(button("cancel-new", "Cancel").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.naming = false;
                        cx.notify();
                    },
                )))
        } else {
            row()
                .child(div().flex_1().min_w_0().child(self.list.clone()))
                .child(save)
                .child(new)
                .child(delete)
        };
        group(self.title).child(controls)
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let decoded = (first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match decoded {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_names_round_trip() {
        let name = "Live Stream (1000kbps)";
        assert_eq!(percent_encode(name), "Live%20Stream%20%281000kbps%29");
        assert_eq!(percent_decode(&percent_encode(name)), name);
    }
}
