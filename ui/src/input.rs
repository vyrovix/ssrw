//! The input page, ported from `src/GUI/PageInput.cpp`.

use std::path::Path;

use gpui::{App, ClickEvent, Context, Div, Entity, EventEmitter, Window, div, prelude::*};

use crate::common::{
    Dropdown, Heights, Picked, ProfileBox, ProfileEvent, Settings, TextField, button, checkbox, group,
    labelled, navigation, page, radio, row, scroll_body, Tip,
};
use crate::system::{self, Source};
use crate::{opengl, x11};

// The names used in the settings, in the order of the lists.
const VIDEO_BACKENDS: [&str; 5] = ["x11", "glinject", "v4l2", "pipewire", "wayland"];
const X11: usize = 0;
const GLINJECT: usize = 1;
const V4L2: usize = 2;
const PIPEWIRE: usize = 3;
const WAYLAND: usize = 4;
const AUDIO_BACKENDS: [&str; 3] = ["alsa", "pulseaudio", "jack"];
const ALSA: usize = 0;
const PULSEAUDIO: usize = 1;
const JACK: usize = 2;
const AREAS: [&str; 3] = ["screen", "fixed", "cursor"];
const SCREEN: usize = 0;
const FIXED: usize = 1;
const CURSOR: usize = 2;
/// Edited by the OpenGL dialog.
const GLINJECT_KEYS: [&str; 6] = [
    "input/glinject_channel",
    "input/glinject_relax_permissions",
    "input/glinject_command",
    "input/glinject_working_directory",
    "input/glinject_auto_launch",
    "input/glinject_limit_fps",
];
const MAX_IMAGE_SIZE: u32 = 10000;

pub(crate) enum InputEvent {
    Back,
    Continue,
}

impl EventEmitter<InputEvent> for InputPage {}

/// Left, top, width and height.
type Rectangle = [u32; 4];

pub(crate) struct InputPage {
    profiles: Entity<ProfileBox>,
    /// The outline of the rectangle that is being typed in, and where it is.
    frame: Option<(x11::Area, Option<x11::Marks>)>,
    screen_labels: Option<x11::Marks>,
    /// Set while an area is being chosen on the screen.
    selecting: bool,
    video_backend: Entity<Dropdown>,
    area: usize,
    screens: Entity<Dropdown>,
    screen_areas: Vec<Rectangle>,
    follow_fullscreen: bool,
    rectangle: [Entity<TextField>; 4],
    v4l2_device: Entity<TextField>,
    v4l2_size: [Entity<TextField>; 2],
    pipewire_source: Entity<TextField>,
    pipewire_size: [Entity<TextField>; 2],
    frame_rate: Entity<TextField>,
    scale: bool,
    scaled_size: [Entity<TextField>; 2],
    record_cursor: bool,
    audio: bool,
    audio_backend: Entity<Dropdown>,
    alsa: Entity<Dropdown>,
    alsa_sources: Vec<Source>,
    pulseaudio: Entity<Dropdown>,
    pulseaudio_sources: Vec<Source>,
    jack_capture: bool,
    jack_playback: bool,
    glinject: Vec<(&'static str, String)>,
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn index(names: &[&str], name: &str, default: usize) -> usize {
    names.iter().position(|n| *n == name).unwrap_or(default)
}

fn descriptions(sources: &[Source]) -> Vec<String> {
    if sources.is_empty() {
        return vec!["(no sources found)".into()];
    }
    sources.iter().map(|s| s.description.clone()).collect()
}

fn source_name(sources: &[Source], index: usize) -> String {
    sources.get(index).map_or_else(String::new, |s| s.name.clone())
}

fn number_field(
    id: &'static str,
    low: u32,
    high: u32,
    tip: Option<&'static str>,
    cx: &mut Context<InputPage>,
) -> Entity<TextField> {
    cx.new(|cx| TextField::new(id, Some((low, high)), tip, cx))
}

impl InputPage {
    pub(crate) fn new(path: &Path, saved: &Settings, cx: &mut Context<Self>) -> Self {
        let profiles = cx.new(|cx| ProfileBox::new("Input profile", "input-profiles", path, cx));
        let video_backend = cx.new(|_| {
            Dropdown::new(
                "video-backend",
                strings(&["X11", "OpenGL", "V4L2", "PipeWire", "Wayland"]),
                Some("The video backend that will be used for recording."),
            )
        });
        let screens = cx.new(|_| {
            Dropdown::new(
                "screens",
                Vec::new(),
                Some("Select what monitor should be recorded in a multi-monitor configuration."),
            )
        });
        let audio_backend = cx.new(|_| {
            Dropdown::new(
                "audio-backend",
                strings(&["ALSA", "PulseAudio", "JACK"]),
                Some("The audio backend that will be used for recording.\nThe ALSA backend will also work on systems that use PulseAudio, but it is better to use the PulseAudio backend directly."),
            )
        });
        let alsa = cx.new(|_| {
            Dropdown::new(
                "alsa",
                Vec::new(),
                Some("The ALSA source that will be used for recording.\nThe default is usually fine. The 'shared' sources allow multiple programs to record at the same time, but they may be less reliable."),
            )
        });
        let pulseaudio = cx.new(|_| {
            Dropdown::new(
                "pulseaudio",
                Vec::new(),
                Some("The PulseAudio source that will be used for recording.\nA 'monitor' is a source that records the audio played by other applications."),
            )
        });
        let size = |id, cx: &mut Context<Self>| number_field(id, 0, MAX_IMAGE_SIZE, None, cx);
        let rectangle = [
            number_field("left", 0, MAX_IMAGE_SIZE, Some("The x coordinate of the upper-left corner of the recorded rectangle.\nHint: You can also change this value with the scroll wheel or the up/down arrows."), cx),
            number_field("top", 0, MAX_IMAGE_SIZE, Some("The y coordinate of the upper-left corner of the recorded rectangle.\nHint: You can also change this value with the scroll wheel or the up/down arrows."), cx),
            number_field("width", 0, MAX_IMAGE_SIZE, Some("The width of the recorded rectangle.\nHint: You can also change this value with the scroll wheel or the up/down arrows."), cx),
            number_field("height", 0, MAX_IMAGE_SIZE, Some("The height of the recorded rectangle.\nHint: You can also change this value with the scroll wheel or the up/down arrows."), cx),
        ];
        let v4l2_device = cx.new(|cx| {
            TextField::new("v4l2-device", None, Some("The V4L2 device to record (e.g. /dev/video0)."), cx)
        });
        let pipewire_source = cx.new(|cx| {
            TextField::new("pipewire-source", None, Some("The PipeWire source to record."), cx)
        });
        let v4l2_size = [size("v4l2-width", cx), size("v4l2-height", cx)];
        let pipewire_size = [size("pipewire-width", cx), size("pipewire-height", cx)];
        let scaled_size = [size("scaled-width", cx), size("scaled-height", cx)];
        let frame_rate = number_field("frame-rate", 1, 1000, Some("The number of frames per second in the final video. Higher frame rates use more CPU time."), cx);
        frame_rate.update(cx, |field, _| field.show_arrows());

        cx.subscribe(&profiles, |this, profiles, event: &ProfileEvent, cx| match event {
            ProfileEvent::Load(settings) => this.load(settings, cx),
            ProfileEvent::Save(file) => {
                let mut settings = Settings::default();
                this.save_profile(&mut settings, cx);
                match settings.save(file) {
                    Ok(()) => {
                        let name = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
                        profiles.update(cx, |profiles, cx| profiles.refresh(name, cx));
                    }
                    Err(error) => eprintln!("Could not save the profile: {error}"),
                }
            }
        })
        .detach();
        for list in [&video_backend, &screens, &audio_backend] {
            cx.subscribe(list, |this, _, _: &Picked, cx| this.sync(cx))
                .detach();
        }

        cx.observe(&screens, |this, screens, cx| {
            if !screens.read(cx).is_open() {
                this.screen_labels = None;
            } else if this.screen_labels.is_none() {
                this.screen_labels = x11::number_screens(&this.screen_areas);
            }
        })
        .detach();

        let mut this = InputPage {
            profiles,
            frame: None,
            screen_labels: None,
            selecting: false,
            video_backend,
            area: SCREEN,
            screens,
            screen_areas: Vec::new(),
            follow_fullscreen: false,
            rectangle,
            v4l2_device,
            v4l2_size,
            pipewire_source,
            pipewire_size,
            frame_rate,
            scale: false,
            scaled_size,
            record_cursor: true,
            audio: true,
            audio_backend,
            alsa,
            alsa_sources: Vec::new(),
            pulseaudio,
            pulseaudio_sources: Vec::new(),
            jack_capture: true,
            jack_playback: false,
            glinject: Vec::new(),
        };
        this.refresh(cx);
        this.load_sources(ALSA, cx);
        this.load_sources(PULSEAUDIO, cx);
        let profile = saved.string("input/profile", "");
        this.profiles
            .update(cx, |profiles, cx| profiles.refresh(&profile, cx));
        this.load(saved, cx);
        this
    }

    pub(crate) fn set_glinject(&mut self, values: Vec<(&'static str, String)>) {
        self.glinject = values;
    }

    /// Removes what the page has drawn on the screen.
    pub(crate) fn hide_marks(&mut self) {
        self.frame = None;
        self.screen_labels = None;
    }

    /// Outlines the rectangle while one of its numbers is being edited.
    fn update_frame(&mut self, window: &Window, cx: &App) {
        let editing = self.video_backend.read(cx).selected() == X11
            && self.rectangle.iter().any(|field| field.read(cx).is_focused(window));
        if !editing {
            self.frame = None;
            return;
        }
        let area = std::array::from_fn(|i| self.rectangle[i].read(cx).number());
        if self.frame.as_ref().is_none_or(|frame| frame.0 != area) {
            self.frame = Some((area, x11::outline(area)));
        }
    }

    /// Lets the user drag a rectangle or click a window on the screen.
    fn select_area(&mut self, window: bool, cx: &mut Context<Self>) {
        if self.selecting {
            return;
        }
        self.selecting = true;
        let chosen = cx.background_spawn(async move { x11::select(window) });
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            this.update(cx, |this, cx| {
                this.selecting = false;
                match chosen {
                    Ok(Some([mut x, mut y, width, height])) => {
                        // Only the size matters when following the cursor.
                        if this.area == CURSOR {
                            (x, y) = (0, 0);
                        }
                        for (field, value) in this.rectangle.iter().zip([x, y, width, height]) {
                            field.update(cx, |field, cx| field.set_number(value, cx));
                        }
                        this.sync(cx);
                    }
                    Ok(None) => {}
                    Err(error) => eprintln!("Can't select an area: {error}"),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Reads the screen configuration again.
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        let areas: Vec<Rectangle> = cx
            .displays()
            .iter()
            .map(|display| {
                let bounds = display.bounds();
                [
                    bounds.origin.x,
                    bounds.origin.y,
                    bounds.size.width,
                    bounds.size.height,
                ]
                .map(|value| f32::from(value).max(0.).round() as u32)
            })
            .collect();
        let combined = combine(&areas);
        let mut items = vec![format!("All screens: {}x{}", combined[2], combined[3])];
        for (i, [x, y, w, h]) in areas.iter().enumerate() {
            items.push(format!("Screen {}: {w}x{h} at {x},{y}", i + 1));
        }
        self.screen_areas = areas;
        self.screens
            .update(cx, |screens, cx| screens.set_items(items, cx));
        self.sync(cx);
    }

    /// Lists the sources of ALSA or PulseAudio, keeping the chosen one.
    fn load_sources(&mut self, backend: usize, cx: &mut Context<Self>) {
        let (list, sources, new) = if backend == ALSA {
            (&self.alsa, &mut self.alsa_sources, system::alsa_sources())
        } else {
            (
                &self.pulseaudio,
                &mut self.pulseaudio_sources,
                system::pulseaudio_sources(),
            )
        };
        let chosen = source_name(sources, list.read(cx).selected());
        *sources = new;
        let index = sources.iter().position(|s| s.name == chosen).unwrap_or(0);
        list.update(cx, |list, cx| {
            list.set_items(descriptions(sources), cx);
            list.select(index, cx);
        });
    }

    fn load(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        let backend = index(&VIDEO_BACKENDS, &settings.string("input/video_backend", ""), X11);
        self.video_backend
            .update(cx, |list, cx| list.select(backend, cx));
        self.area = index(&AREAS, &settings.string("input/video_x11_area", ""), SCREEN);
        let screen = settings.number("input/video_x11_screen", 0) as usize;
        self.screens.update(cx, |list, cx| list.select(screen, cx));
        self.follow_fullscreen = settings.flag("input/video_x11_follow_fullscreen", false);

        let numbers = [
            (&self.rectangle[0], "input/video_x11_x", 0),
            (&self.rectangle[1], "input/video_x11_y", 0),
            (&self.rectangle[2], "input/video_x11_width", 800),
            (&self.rectangle[3], "input/video_x11_height", 600),
            (&self.v4l2_size[0], "input/video_v4l2_width", 800),
            (&self.v4l2_size[1], "input/video_v4l2_height", 600),
            (&self.pipewire_size[0], "input/video_pipewire_width", 800),
            (&self.pipewire_size[1], "input/video_pipewire_height", 600),
            (&self.frame_rate, "input/video_frame_rate", 30),
            (&self.scaled_size[0], "input/video_scaled_width", 854),
            (&self.scaled_size[1], "input/video_scaled_height", 480),
        ];
        for (field, name, default) in numbers {
            let value = settings.number(name, default);
            field.update(cx, |field, cx| field.set_number(value, cx));
        }
        let device = settings.string("input/video_v4l2_device", "/dev/video0");
        self.v4l2_device
            .update(cx, |field, cx| field.set_text(device, cx));
        let source = settings.string("input/video_pipewire_source", "");
        self.pipewire_source
            .update(cx, |field, cx| field.set_text(source, cx));

        self.scale = settings.flag("input/video_scale", false);
        self.record_cursor = settings.flag("input/video_record_cursor", true);
        self.audio = settings.flag("input/audio_enabled", true);
        let default = if self.pulseaudio_sources.is_empty() {
            ALSA
        } else {
            PULSEAUDIO
        };
        let backend = index(&AUDIO_BACKENDS, &settings.string("input/audio_backend", ""), default);
        self.audio_backend
            .update(cx, |list, cx| list.select(backend, cx));
        for (list, sources, name) in [
            (&self.alsa, &self.alsa_sources, "input/audio_alsa_source"),
            (
                &self.pulseaudio,
                &self.pulseaudio_sources,
                "input/audio_pulseaudio_source",
            ),
        ] {
            let wanted = settings.string(name, "");
            let index = sources.iter().position(|s| s.name == wanted).unwrap_or(0);
            list.update(cx, |list, cx| list.select(index, cx));
        }
        self.jack_capture = settings.flag("input/audio_jack_connect_system_capture", true);
        self.jack_playback = settings.flag("input/audio_jack_connect_system_playback", false);
        self.glinject = GLINJECT_KEYS
            .iter()
            .filter_map(|key| settings.get(key).map(|value| (*key, value)))
            .collect();
        self.sync(cx);
    }

    /// Saves the page and the name of the chosen profile.
    pub(crate) fn save(&self, settings: &mut Settings, cx: &gpui::App) {
        settings.set("input/profile", self.profiles.read(cx).selected_name(cx));
        self.save_profile(settings, cx);
    }

    fn save_profile(&self, settings: &mut Settings, cx: &gpui::App) {
        let backend = self.video_backend.read(cx).selected();
        settings.set("input/video_backend", VIDEO_BACKENDS[backend]);
        settings.set("input/video_x11_area", AREAS[self.area]);
        settings.set("input/video_x11_screen", self.screens.read(cx).selected());
        settings.set("input/video_x11_follow_fullscreen", self.follow_fullscreen);
        for (field, name) in [
            (&self.rectangle[0], "input/video_x11_x"),
            (&self.rectangle[1], "input/video_x11_y"),
            (&self.rectangle[2], "input/video_x11_width"),
            (&self.rectangle[3], "input/video_x11_height"),
            (&self.v4l2_size[0], "input/video_v4l2_width"),
            (&self.v4l2_size[1], "input/video_v4l2_height"),
            (&self.pipewire_size[0], "input/video_pipewire_width"),
            (&self.pipewire_size[1], "input/video_pipewire_height"),
            (&self.frame_rate, "input/video_frame_rate"),
            (&self.scaled_size[0], "input/video_scaled_width"),
            (&self.scaled_size[1], "input/video_scaled_height"),
        ] {
            settings.set(name, field.read(cx).number());
        }
        settings.set("input/video_v4l2_device", self.v4l2_device.read(cx).text());
        settings.set(
            "input/video_pipewire_source",
            self.pipewire_source.read(cx).text(),
        );
        settings.set("input/video_scale", self.scale);
        settings.set("input/video_record_cursor", self.record_cursor);
        settings.set("input/audio_enabled", self.audio);
        let audio = self.audio_backend.read(cx).selected();
        settings.set("input/audio_backend", AUDIO_BACKENDS[audio]);
        // An empty list means the tool failed: keep the saved source.
        for (list, sources, name) in [
            (&self.alsa, &self.alsa_sources, "input/audio_alsa_source"),
            (
                &self.pulseaudio,
                &self.pulseaudio_sources,
                "input/audio_pulseaudio_source",
            ),
        ] {
            if !sources.is_empty() {
                settings.set(name, source_name(sources, list.read(cx).selected()));
            }
        }
        settings.set("input/audio_jack_connect_system_capture", self.jack_capture);
        settings.set("input/audio_jack_connect_system_playback", self.jack_playback);
        for (key, value) in &self.glinject {
            settings.set(key, value);
        }
    }

    pub(crate) fn audio_enabled(&self) -> bool {
        self.audio
    }

    /// The size of the video source, or zero if it is not known in advance.
    pub(crate) fn video_size(&self, cx: &gpui::App) -> [u32; 2] {
        let [width, height] = match self.video_backend.read(cx).selected() {
            X11 => [&self.rectangle[2], &self.rectangle[3]],
            V4L2 => [&self.v4l2_size[0], &self.v4l2_size[1]],
            PIPEWIRE => [&self.pipewire_size[0], &self.pipewire_size[1]],
            _ => return [0, 0],
        };
        [width.read(cx).number(), height.read(cx).number()]
    }

    /// Whether a fixed rectangle of the screen is recorded.
    pub(crate) fn records_fixed_area(&self, cx: &gpui::App) -> bool {
        self.video_backend.read(cx).selected() == X11 && self.area == FIXED
    }

    /// Enables the fields that apply, and fills in the recorded rectangle.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let area = self.area;
        let follow = area == CURSOR && self.follow_fullscreen;
        let position = area == FIXED;
        let size = area == FIXED || (area == CURSOR && !follow);
        for (i, field) in self.rectangle.iter().enumerate() {
            let enabled = if i < 2 { position } else { size };
            field.update(cx, |field, cx| field.set_enabled(enabled, cx));
        }
        let rectangle = if area == SCREEN {
            let chosen = self.screens.read(cx).selected().checked_sub(1);
            Some(match chosen.and_then(|i| self.screen_areas.get(i)) {
                Some(screen) => *screen,
                None => combine(&self.screen_areas),
            })
        } else if follow {
            Some(self.screen_areas.first().copied().unwrap_or_default())
        } else {
            None
        };
        if let Some(rectangle) = rectangle {
            for (field, value) in self.rectangle.iter().zip(rectangle) {
                field.update(cx, |field, cx| field.set_number(value, cx));
            }
        } else if area == CURSOR {
            for field in &self.rectangle[..2] {
                field.update(cx, |field, cx| field.set_number(0, cx));
            }
        }
        self.screens
            .update(cx, |list, cx| list.set_enabled(area == SCREEN, cx));
        for field in &self.scaled_size {
            field.update(cx, |field, cx| field.set_enabled(self.scale, cx));
        }
        for list in [&self.audio_backend, &self.alsa, &self.pulseaudio] {
            list.update(cx, |list, cx| list.set_enabled(self.audio, cx));
        }
        cx.notify();
    }

    fn video_group(&self, cx: &mut Context<Self>) -> Div {
        let backend = self.video_backend.read(cx).selected();
        let area_radio = |id: &'static str, label: &'static str, area: usize, cx: &mut Context<Self>| {
            radio(id, label, self.area == area).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.area = area;
                    this.sync(cx);
                },
            ))
        };
        let pair = |labels: [&'static str; 2], fields: &[Entity<TextField>]| {
            row()
                .child(labels[0])
                .child(div().flex_1().child(fields[0].clone()))
                .child(labels[1])
                .child(div().flex_1().child(fields[1].clone()))
        };
        let cursor_recordable = matches!(backend, X11 | GLINJECT | WAYLAND);
        group("Video input")
            .child(labelled("Backend:", self.video_backend.clone()))
            .when(backend == X11, |el| {
                let follow_possible = self.area == CURSOR;
                el.child(
                    row()
                        .child(area_radio("area-screen", "Record the entire screen", SCREEN, cx))
                        .child(div().flex_1().min_w_0().child(self.screens.clone())),
                )
                .child(area_radio("area-fixed", "Record a fixed rectangle", FIXED, cx))
                .child(
                    row()
                        .flex_wrap()
                        .child(area_radio("area-cursor", "Follow the cursor", CURSOR, cx))
                        .child(
                            checkbox("follow", "Record entire screen with cursor", self.follow_fullscreen)
                                .tip("Record the entire screen on which the cursor is located, rather than following the cursor position.")
                                .when(!follow_possible, |el| el.opacity(0.5))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    if follow_possible {
                                        this.follow_fullscreen = !this.follow_fullscreen;
                                        this.sync(cx);
                                    }
                                })),
                        ),
                )
                .child({
                    let possible = self.area == FIXED
                        || (self.area == CURSOR && !self.follow_fullscreen);
                    let choose = |id, label, window: bool, cx: &mut Context<Self>| {
                        button(id, label)
                            .when(!possible, |el| el.opacity(0.5).cursor_default())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if possible {
                                    this.select_area(window, cx);
                                }
                            }))
                    };
                    row()
                        .child(choose("select-rectangle", "Select rectangle...", false, cx))
                        .child(choose("select-window", "Select window...", true, cx))
                })
                .child(pair(["Left:", "Top:"], &self.rectangle[..2]))
                .child(pair(["Width:", "Height:"], &self.rectangle[2..]))
            })
            .when(backend == GLINJECT, |el| {
                el.child(row().child(button("opengl", "OpenGL settings...").on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        opengl::open(cx.weak_entity(), this.glinject.clone(), cx)
                    }),
                )))
            })
            .when(backend == V4L2, |el| {
                el.child(labelled("V4L2 device:", self.v4l2_device.clone()))
                    .child(pair(["Width:", "Height:"], &self.v4l2_size))
            })
            .when(backend == PIPEWIRE, |el| {
                el.child(labelled("Source:", self.pipewire_source.clone()))
                    .child(pair(["Width:", "Height:"], &self.pipewire_size))
            })
            .child(labelled("Frame rate:", self.frame_rate.clone()))
            .child(
                checkbox("scale", "Scale video", self.scale)
                    .tip("Enable or disable scaling. Scaling uses more CPU time, but if the scaled video is smaller, it could make the encoding faster.")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.scale = !this.scale;
                        this.sync(cx);
                    })),
            )
            .child(pair(["Scaled width:", "Scaled height:"], &self.scaled_size))
            .child(
                checkbox("cursor", "Record cursor", self.record_cursor)
                    .when(!cursor_recordable, |el| el.opacity(0.5))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if cursor_recordable {
                            this.record_cursor = !this.record_cursor;
                            cx.notify();
                        }
                    })),
            )
    }

    fn audio_group(&self, cx: &mut Context<Self>) -> Div {
        let backend = self.audio_backend.read(cx).selected();
        let audio = self.audio;
        let jack = |id: &'static str,
                    label: &'static str,
                    tip: &'static str,
                    checked: bool,
                    flip: fn(&mut Self),
                    cx: &mut Context<Self>| {
            checkbox(id, label, checked)
                .tip(tip)
                .when(!audio, |el| el.opacity(0.5))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.audio {
                        flip(this);
                        cx.notify();
                    }
                }))
        };
        let source = |list: &Entity<Dropdown>, backend: usize, cx: &mut Context<Self>| {
            let refresh = button("refresh", "Refresh")
                .tip("Refreshes the list of sources.")
                .when(!audio, |el| el.opacity(0.5))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.audio {
                        this.load_sources(backend, cx);
                        cx.notify();
                    }
                }));
            row()
                .child(div().flex_1().min_w_0().child(labelled("Source:", list.clone())))
                .child(refresh)
        };
        group("Audio input")
            .child(
                checkbox("audio", "Record audio", self.audio).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.audio = !this.audio;
                        this.sync(cx);
                    },
                )),
            )
            .child(labelled("Backend:", self.audio_backend.clone()))
            .when(backend == ALSA, |el| el.child(source(&self.alsa, ALSA, cx)))
            .when(backend == PULSEAUDIO, |el| {
                el.child(source(&self.pulseaudio, PULSEAUDIO, cx))
            })
            .when(backend == JACK, |el| {
                el.child(jack(
                    "jack-capture",
                    "Record system microphone",
                    "If checked, the ports will be automatically connected to the system capture ports.",
                    self.jack_capture,
                    |this| this.jack_capture = !this.jack_capture,
                    cx,
                ))
                .child(jack(
                    "jack-playback",
                    "Record system speakers",
                    "If checked, the ports will be automatically connected to anything that connects to the system playback ports.",
                    self.jack_playback,
                    |this| this.jack_playback = !this.jack_playback,
                    cx,
                ))
            })
    }
}

/// The smallest rectangle around all screens.
fn combine(areas: &[Rectangle]) -> Rectangle {
    let Some(&[mut left, mut top, width, height]) = areas.first() else {
        return Rectangle::default();
    };
    let (mut right, mut bottom) = (left + width, top + height);
    for &[x, y, w, h] in areas {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x + w);
        bottom = bottom.max(y + h);
    }
    [left, top, right - left, bottom - top]
}

impl Heights for InputPage {
    fn options(&self) -> Vec<usize> {
        vec![VIDEO_BACKENDS.len(), AREAS.len(), AUDIO_BACKENDS.len()]
    }

    fn choose(&mut self, option: usize, choice: usize, cx: &mut Context<Self>) {
        match option {
            0 => self
                .video_backend
                .update(cx, |list, cx| list.select(choice, cx)),
            1 => self.area = choice,
            _ => self
                .audio_backend
                .update(cx, |list, cx| list.select(choice, cx)),
        }
        self.sync(cx);
    }
}

impl Render for InputPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_frame(window, cx);
        let contents = scroll_body("input")
            .child(div().flex_shrink_0().child(self.profiles.clone()))
            .child(self.video_group(cx))
            .child(self.audio_group(cx));
        let footer = navigation(
            button("back", "← Back")
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(InputEvent::Back))),
            button("continue", "→ Continue")
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(InputEvent::Continue))),
        );
        page(window, "SimpleScreenRecorder".into(), contents, footer)
    }
}
