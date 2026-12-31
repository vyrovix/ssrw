//! The output page, ported from `src/GUI/PageOutput.cpp`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use gpui::{
    App, ClickEvent, Context, Div, Entity, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent,
    PromptLevel, Window, div, prelude::*, px, rgb,
};

use crate::common::{
    Dropdown, Heights, Picked, ProfileBox, ProfileEvent, Settings, TextField, button, checkbox, group,
    alert, labelled, navigation, page, row, scroll_body, Tip,
};
use crate::system;

/// Name, ffmpeg name (also the file extension, except for Matroska), and the
/// supported video and audio codecs as indices into the lists below.
const CONTAINERS: [(&str, &str, &str, &[usize], &[usize]); 4] = [
    ("Matroska (MKV)", "matroska", "mkv", &[0, 1, 2], &[0, 1, 2, 3]),
    ("MP4", "mp4", "mp4", &[0], &[0, 1, 2]),
    ("WebM", "webm", "webm", &[1], &[0]),
    ("OGG", "ogg", "ogg", &[2], &[0]),
];
const CONTAINER_NAMES: [&str; 5] = ["mkv", "mp4", "webm", "ogg", "other"];
const CONTAINER_OTHER: usize = 4;
const VIDEO_CODECS: [(&str, &str, &str); 3] = [
    ("H.264", "h264", "libx264"),
    ("VP8", "vp8", "libvpx"),
    ("Theora", "theora", "libtheora"),
];
const H264: usize = 0;
const VP8: usize = 1;
const VIDEO_OTHER: usize = 3;
const AUDIO_CODECS: [(&str, &str, &str); 4] = [
    ("Vorbis", "vorbis", "libvorbis"),
    ("MP3", "mp3", "libmp3lame"),
    ("AAC", "aac", "libvo_aacenc"),
    ("Uncompressed", "uncompressed", "pcm_s16le"),
];
const UNCOMPRESSED: usize = 3;
const AUDIO_OTHER: usize = 4;
/// Saved as numbers.
const PRESETS: [&str; 10] = [
    "ultrafast", "superfast", "veryfast", "faster", "fast", "medium", "slow", "slower",
    "veryslow", "placebo",
];
const MAX_CRF: u32 = 51;

pub(crate) enum OutputEvent {
    Back,
    Continue,
}

impl EventEmitter<OutputEvent> for OutputPage {}

pub(crate) struct OutputPage {
    profiles: Entity<ProfileBox>,
    file: Entity<TextField>,
    separate_files: bool,
    add_timestamp: bool,
    container: Entity<Dropdown>,
    container_av: Entity<Dropdown>,
    containers_av: Vec<String>,
    video_codec: Entity<Dropdown>,
    video_codec_av: Entity<Dropdown>,
    video_codecs_av: Vec<String>,
    video_kbit_rate: Entity<TextField>,
    crf: u32,
    preset: Entity<Dropdown>,
    cpu_used: Entity<Dropdown>,
    video_options: Entity<TextField>,
    frame_skipping: bool,
    audio: bool,
    audio_codec: Entity<Dropdown>,
    audio_codec_av: Entity<Dropdown>,
    audio_codecs_av: Vec<String>,
    audio_kbit_rate: Entity<TextField>,
    audio_options: Entity<TextField>,
    /// The extensions of the container chosen before the last change.
    suffixes: Vec<String>,
}

fn list(
    id: &'static str,
    items: Vec<String>,
    tip: &'static str,
    cx: &mut Context<OutputPage>,
) -> Entity<Dropdown> {
    cx.new(|_| Dropdown::new(id, items, Some(tip)))
}

fn field(
    id: &'static str,
    range: Option<(u32, u32)>,
    tip: &'static str,
    cx: &mut Context<OutputPage>,
) -> Entity<TextField> {
    cx.new(|cx| TextField::new(id, range, Some(tip), cx))
}

/// Adds the saved name to a list that lacks it, so that it is not lost.
fn choose(
    list: &Entity<Dropdown>,
    names: &mut Vec<String>,
    wanted: Option<String>,
    cx: &mut Context<OutputPage>,
) {
    let index = match wanted.filter(|name| !name.is_empty()) {
        Some(name) => names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name);
            names.len() - 1
        }),
        None => 0,
    };
    list.update(cx, |list, cx| {
        list.set_items(names.clone(), cx);
        list.select(index, cx);
    });
}

/// The XDG videos or documents directory, or else the home directory.
fn recordings_dir() -> PathBuf {
    let home = env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let config = env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map_or_else(|| home.join(".config"), PathBuf::from);
    let text = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    for (key, fallback) in [("XDG_VIDEOS_DIR", "Videos"), ("XDG_DOCUMENTS_DIR", "Documents")] {
        let dir = text
            .lines()
            .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix("=\""))
            .map(|value| value.trim_end_matches('"'))
            .map(|value| match value.strip_prefix("$HOME/") {
                Some(rest) => home.join(rest),
                None => PathBuf::from(value),
            })
            .unwrap_or_else(|| home.join(fallback));
        if dir.is_dir() {
            return dir;
        }
    }
    home
}

/// Changes the extension of `file` if it belonged to the old container.
fn change_suffix(file: &str, old: &[String], new: &[String]) -> Option<String> {
    if file.is_empty() || file.contains("://") {
        return None;
    }
    let path = Path::new(file);
    let suffix = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let matches = |list: &[String]| {
        (suffix.is_empty() && list.is_empty()) || list.iter().any(|s| s.eq_ignore_ascii_case(suffix))
    };
    if !matches(old) || matches(new) {
        return None;
    }
    let extension = new.first().map_or("", String::as_str);
    Some(path.with_extension(extension).to_string_lossy().into_owned())
}

impl OutputPage {
    pub(crate) fn new(path: &Path, saved: &Settings, cx: &mut Context<Self>) -> Self {
        let profiles = cx.new(|cx| ProfileBox::new("Output profile", "output-profiles", path, cx));
        let (video_codecs_av, audio_codecs_av) = system::encoders();
        let containers_av = system::muxers();

        let file = field("file", None, "The recording will be saved to this location.", cx);
        let mut containers: Vec<String> = CONTAINERS.iter().map(|c| c.0.into()).collect();
        for (i, container) in CONTAINERS.iter().enumerate() {
            if !containers_av.is_empty() && !containers_av.iter().any(|n| n == container.1) {
                containers[i].push_str(" (not installed)");
            }
        }
        containers.push("Other...".into());
        let container = list("container", containers, "The container (file format) that will be used to save the recording.\nNote that not all codecs are supported by all containers, and that not all media players can read all file formats.\n- Matroska (MKV) supports all the codecs, but is less well-known.\n- MP4 is the most well-known format and will play on almost any modern media player, but supports only H.264 video\n   (and many media players only support AAC audio).\n- WebM is intended for embedding video into websites (with the HTML5 <video> tag). The format was created by Google.\n   WebM is supported by default in Firefox, Chrome and Opera, and plugins are available for Internet Explorer and Safari.\n   It supports only VP8 and Vorbis.\n- OGG supports only Theora and Vorbis.", cx);
        let container_av = list("container-av", containers_av.clone(), "For advanced users. You can use any libav/ffmpeg format, but many of them are not useful or may not work.", cx);
        let video_codec = list("video-codec", Vec::new(), "The codec that will be used to compress the video stream.\n- H.264 (libx264) is by far the best codec - high quality and very fast.\n- VP8 (libvpx) is quite good but also quite slow.\n- Theora (libtheora) isn't really recommended because the quality isn't very good.", cx);
        let video_codec_av = list("video-codec-av", video_codecs_av.clone(), "For advanced users. You can use any libav/ffmpeg video codec, but many of them are not useful or may not work.", cx);
        let video_kbit_rate = field("video-rate", Some((0, 999_999)), "The video bit rate (in kilobit per second). A higher value means a higher quality.\nIf you have no idea where to start, try 5000 and change it if needed.", cx);
        let preset = list("preset", PRESETS.iter().map(|p| p.to_string()).collect(), "The encoding speed. A higher speed uses less CPU (making higher recording frame rates possible),\nbut results in larger files. The quality shouldn't be affected too much.", cx);
        let speeds = ["5 (fastest)", "4", "3", "2", "1", "0 (slowest)"];
        let cpu_used = list("cpu-used", speeds.iter().map(|s| s.to_string()).collect(), "The encoding speed. A higher value uses *less* CPU time. (I didn't choose the name, this is the name\nused by the VP8 encoder). Higher values result in lower quality video, unless you increase the bit rate too.", cx);
        let video_options = field("video-options", None, "Custom codec options separated by commas (e.g. option1=value1,option2=value2,option3=value3)", cx);
        let audio_codec = list("audio-codec", Vec::new(), "The codec that will be used to compress the audio stream. You shouldn't worry too much about\nthis, because the size of the audio data is usually negligible compared to the size of the video data.\nAnd if you're only recording your own voice (i.e. no music), the quality won't matter that much anyway.\n- Vorbis (libvorbis) is great, this is the recommended codec.\n- MP3 (libmp3lame) is reasonably good.\n- AAC is a good codec, but the implementations used here (libvo_aacenc or the experimental ffmpeg aac encoder)\n   are pretty bad. Only use it if you have no other choice.\n- Uncompressed will simply store the sound data without compressing it. The file will be quite large, but it's very fast.", cx);
        let audio_codec_av = list("audio-codec-av", audio_codecs_av.clone(), "For advanced users. You can use any libav/ffmpeg audio codec, but many of them are not useful or may not work.", cx);
        let audio_kbit_rate = field("audio-rate", Some((0, 999_999)), "The audio bit rate (in kilobit per second). A higher value means a higher quality. The typical value is 128.", cx);
        for field in [&video_kbit_rate, &audio_kbit_rate] {
            field.update(cx, |field, _| field.hide_arrows());
        }
        let audio_options = field("audio-options", None, "Custom codec options separated by commas (e.g. option1=value1,option2=value2,option3=value3)", cx);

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
        for changed in [&container, &container_av] {
            cx.subscribe(changed, |this, _, _: &Picked, cx| this.container_changed(cx))
                .detach();
        }
        for changed in [&video_codec, &audio_codec] {
            cx.subscribe(changed, |_, _, _: &Picked, cx| cx.notify())
                .detach();
        }

        let mut this = OutputPage {
            profiles,
            file,
            separate_files: false,
            add_timestamp: true,
            container,
            container_av,
            containers_av,
            video_codec,
            video_codec_av,
            video_codecs_av,
            video_kbit_rate,
            crf: 23,
            preset,
            cpu_used,
            video_options,
            frame_skipping: true,
            audio: true,
            audio_codec,
            audio_codec_av,
            audio_codecs_av,
            audio_kbit_rate,
            audio_options,
            suffixes: Vec::new(),
        };
        let profile = saved.string("output/profile", "");
        this.profiles
            .update(cx, |profiles, cx| profiles.refresh(&profile, cx));
        this.load(saved, cx);
        this
    }

    /// Whether the input page records audio.
    pub(crate) fn set_audio(&mut self, audio: bool, cx: &mut Context<Self>) {
        self.audio = audio;
        cx.notify();
    }

    fn video_installed(&self, name: &str) -> bool {
        self.video_codecs_av.is_empty() || self.video_codecs_av.iter().any(|n| n == name)
    }

    fn audio_installed(&self, name: &str) -> bool {
        // FFmpeg's own AAC encoder stands in for libvo_aacenc.
        let name = if name == "libvo_aacenc" { "aac" } else { name };
        self.audio_codecs_av.is_empty() || self.audio_codecs_av.iter().any(|n| n == name)
    }

    fn load(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        let installed = |name: &str| {
            self.containers_av.is_empty() || self.containers_av.iter().any(|n| n == name)
        };
        let default_container = CONTAINERS.iter().position(|c| installed(c.1)).unwrap_or(0);
        let (_, _, extension, video, audio) = CONTAINERS[default_container];
        let default_video = video
            .iter()
            .copied()
            .find(|&i| self.video_installed(VIDEO_CODECS[i].2))
            .unwrap_or(0);
        let default_audio = audio
            .iter()
            .copied()
            .find(|&i| self.audio_installed(AUDIO_CODECS[i].2))
            .unwrap_or(0);
        let default_file = recordings_dir().join(format!("simplescreenrecorder.{extension}"));

        let file = settings.string("output/file", &default_file.to_string_lossy());
        self.file.update(cx, |field, cx| field.set_text(file, cx));
        self.separate_files = settings.flag("output/separate_files", false);
        self.add_timestamp = settings.flag("output/add_timestamp", true);
        let name = settings.string("output/container", "");
        let container = CONTAINER_NAMES
            .iter()
            .position(|n| *n == name)
            .unwrap_or(default_container);
        self.container
            .update(cx, |list, cx| list.select(container, cx));
        choose(
            &self.container_av,
            &mut self.containers_av,
            settings.get("output/container_av"),
            cx,
        );

        let name = settings.string("output/video_codec", "");
        let video = VIDEO_CODECS
            .iter()
            .position(|c| c.1 == name)
            .or((name == "other").then_some(VIDEO_OTHER))
            .unwrap_or(default_video);
        let name = settings.string("output/audio_codec", "");
        let audio = AUDIO_CODECS
            .iter()
            .position(|c| c.1 == name)
            .or((name == "other").then_some(AUDIO_OTHER))
            .unwrap_or(default_audio);
        self.label_codecs(container, cx);
        self.video_codec
            .update(cx, |list, cx| list.select(video, cx));
        self.audio_codec
            .update(cx, |list, cx| list.select(audio, cx));
        choose(
            &self.video_codec_av,
            &mut self.video_codecs_av,
            settings.get("output/video_codec_av"),
            cx,
        );
        choose(
            &self.audio_codec_av,
            &mut self.audio_codecs_av,
            settings.get("output/audio_codec_av"),
            cx,
        );

        for (field, name, default) in [
            (&self.video_kbit_rate, "output/video_kbit_rate", 5000),
            (&self.audio_kbit_rate, "output/audio_kbit_rate", 128),
        ] {
            let value = settings.number(name, default);
            field.update(cx, |field, cx| field.set_number(value, cx));
        }
        for (field, name) in [
            (&self.video_options, "output/video_options"),
            (&self.audio_options, "output/audio_options"),
        ] {
            let value = settings.string(name, "");
            field.update(cx, |field, cx| field.set_text(value, cx));
        }
        self.crf = settings.number("output/video_h264_crf", 23).min(MAX_CRF);
        let preset = settings.number("output/video_h264_preset", 1) as usize;
        self.preset.update(cx, |list, cx| list.select(preset, cx));
        let used = settings.number("output/video_vp8_cpu_used", 5).min(5);
        self.cpu_used
            .update(cx, |list, cx| list.select(5 - used as usize, cx));
        self.frame_skipping = settings.flag("output/video_allow_frame_skipping", true);
        self.suffixes = self.container_suffixes(cx);
        cx.notify();
    }

    /// Where the recording will be saved.
    pub(crate) fn file(&self, cx: &App) -> String {
        self.file.read(cx).text().to_string()
    }

    /// Saves the page and the name of the chosen profile.
    pub(crate) fn save(&self, settings: &mut Settings, cx: &App) {
        settings.set("output/profile", self.profiles.read(cx).selected_name(cx));
        self.save_profile(settings, cx);
    }

    fn save_profile(&self, settings: &mut Settings, cx: &App) {
        let selected = |list: &Entity<Dropdown>| list.read(cx).selected();
        let chosen = |list: &Entity<Dropdown>, names: &[String]| {
            names.get(list.read(cx).selected()).cloned().unwrap_or_default()
        };
        settings.set("output/file", self.file.read(cx).text());
        settings.set("output/separate_files", self.separate_files);
        settings.set("output/add_timestamp", self.add_timestamp);
        settings.set("output/container", CONTAINER_NAMES[selected(&self.container)]);
        settings.set(
            "output/container_av",
            chosen(&self.container_av, &self.containers_av),
        );
        let video = VIDEO_CODECS.get(selected(&self.video_codec));
        settings.set("output/video_codec", video.map_or("other", |c| c.1));
        settings.set(
            "output/video_codec_av",
            chosen(&self.video_codec_av, &self.video_codecs_av),
        );
        settings.set(
            "output/video_kbit_rate",
            self.video_kbit_rate.read(cx).number(),
        );
        settings.set("output/video_h264_crf", self.crf);
        settings.set("output/video_h264_preset", selected(&self.preset));
        settings.set("output/video_vp8_cpu_used", 5 - selected(&self.cpu_used).min(5));
        settings.set("output/video_options", self.video_options.read(cx).text());
        settings.set("output/video_allow_frame_skipping", self.frame_skipping);
        let audio = AUDIO_CODECS.get(selected(&self.audio_codec));
        settings.set("output/audio_codec", audio.map_or("other", |c| c.1));
        settings.set(
            "output/audio_codec_av",
            chosen(&self.audio_codec_av, &self.audio_codecs_av),
        );
        settings.set(
            "output/audio_kbit_rate",
            self.audio_kbit_rate.read(cx).number(),
        );
        settings.set("output/audio_options", self.audio_options.read(cx).text());
    }

    fn container_suffixes(&self, cx: &App) -> Vec<String> {
        match CONTAINERS.get(self.container.read(cx).selected()) {
            Some(container) => vec![container.2.into()],
            None => self
                .containers_av
                .get(self.container_av.read(cx).selected())
                .map_or_else(Vec::new, |name| system::extensions(name)),
        }
    }

    /// Marks the codecs that are missing or that the container cannot hold.
    fn label_codecs(&mut self, container: usize, cx: &mut Context<Self>) {
        let container = CONTAINERS.get(container);
        let label = |name: &str, installed: bool, supported: bool| {
            if !installed {
                format!("{name} (not installed)")
            } else if !supported {
                format!("{name} (not supported by container)")
            } else {
                name.to_string()
            }
        };
        let mut video: Vec<String> = VIDEO_CODECS
            .iter()
            .enumerate()
            .map(|(i, codec)| {
                let supported = container.is_none_or(|c| c.3.contains(&i));
                label(codec.0, self.video_installed(codec.2), supported)
            })
            .collect();
        video.push("Other...".into());
        let mut audio: Vec<String> = AUDIO_CODECS
            .iter()
            .enumerate()
            .map(|(i, codec)| {
                let supported = container.is_none_or(|c| c.4.contains(&i));
                label(codec.0, self.audio_installed(codec.2), supported)
            })
            .collect();
        audio.push("Other...".into());
        self.video_codec
            .update(cx, |list, cx| list.set_items(video, cx));
        self.audio_codec
            .update(cx, |list, cx| list.set_items(audio, cx));
    }

    fn container_changed(&mut self, cx: &mut Context<Self>) {
        let new = self.container_suffixes(cx);
        if let Some(file) = change_suffix(self.file.read(cx).text(), &self.suffixes, &new) {
            self.file.update(cx, |field, cx| field.set_text(file, cx));
        }
        self.suffixes = new;
        let container = self.container.read(cx).selected();
        self.label_codecs(container, cx);
        cx.notify();
    }

    fn browse(&mut self, cx: &mut Context<Self>) {
        let current = PathBuf::from(self.file.read(cx).text());
        let dir = current
            .parent()
            .filter(|dir| dir.is_dir())
            .map_or_else(recordings_dir, Path::to_path_buf);
        let name = current.file_name().and_then(|n| n.to_str());
        let answer = cx.prompt_for_new_path(&dir, name);
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = answer.await {
                this.update(cx, |this, cx| this.picked_file(path, cx)).ok();
            }
        })
        .detach();
    }

    /// The container follows the extension of the chosen file.
    fn picked_file(&mut self, mut path: PathBuf, cx: &mut Context<Self>) {
        match path.extension().and_then(|e| e.to_str()) {
            None => {
                if let Some(suffix) = self.suffixes.first() {
                    path.set_extension(suffix);
                }
            }
            Some(suffix) => {
                let found = CONTAINERS
                    .iter()
                    .position(|c| c.2.eq_ignore_ascii_case(suffix));
                if let Some(container) = found {
                    self.container
                        .update(cx, |list, cx| list.select(container, cx));
                }
            }
        }
        let file = path.to_string_lossy().into_owned();
        self.file.update(cx, |field, cx| field.set_text(file, cx));
        self.suffixes = self.container_suffixes(cx);
        let container = self.container.read(cx).selected();
        self.label_codecs(container, cx);
        cx.notify();
    }

    /// The constant rate factor, set by clicking or dragging along the track.
    fn slider(&self, cx: &mut Context<Self>) -> Div {
        let steps = (0..=MAX_CRF).map(|value| {
            let handle = value == self.crf;
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().w_full().h(px(4.)).bg(rgb(0xb8b6b3)))
                .when(handle, |el| {
                    el.relative().child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .w(px(8.))
                            .h(px(18.))
                            .rounded(px(3.))
                            .bg(rgb(0x5e5c64)),
                    )
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        this.crf = value;
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        this.crf = value;
                        cx.notify();
                    }
                }))
        });
        row()
            .child(
                div()
                    .id("crf")
                    .flex()
                    .flex_1()
                    .h(px(24.))
                    .cursor_pointer()
                    .children(steps)
                    .tip("This setting changes the video quality. A lower value means a higher quality.\nThe allowed range is 0-51 (0 means lossless, the default is 23)."),
            )
            .child(div().w(px(22.)).child(self.crf.to_string()))
    }

    fn proceed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file.read(cx).text().is_empty() {
            alert(
                PromptLevel::Critical,
                "You did not select an output file!",
                window,
                cx,
            );
            return;
        }
        cx.emit(OutputEvent::Continue);
    }
}

impl OutputPage {
    /// A list, with the list of other names beside it when "Other..." is chosen.
    fn with_other(&self, list: &Entity<Dropdown>, names: &Entity<Dropdown>, other: bool) -> Div {
        row()
            .child(div().flex_1().min_w_0().child(list.clone()))
            .when(other, |el| {
                el.child(div().flex_1().min_w_0().child(names.clone()))
            })
    }
}

impl Heights for OutputPage {
    fn options(&self) -> Vec<usize> {
        // Each with one more for "Other...".
        vec![
            CONTAINERS.len() + 1,
            VIDEO_CODECS.len() + 1,
            AUDIO_CODECS.len() + 1,
        ]
    }

    fn choose(&mut self, option: usize, choice: usize, cx: &mut Context<Self>) {
        // The audio group is only shown when audio is recorded.
        self.audio = true;
        // MP4 as the other container, which adds a warning below it.
        if let Some(mp4) = self.containers_av.iter().position(|name| name == "mp4") {
            self.container_av
                .update(cx, |list, cx| list.select(mp4, cx));
        }
        let list = [&self.container, &self.video_codec, &self.audio_codec][option];
        list.update(cx, |list, cx| list.select(choice, cx));
    }
}

impl Render for OutputPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let container = self.container.read(cx).selected();
        let video = self.video_codec.read(cx).selected();
        let audio = self.audio_codec.read(cx).selected();
        let mp4 = match CONTAINERS.get(container) {
            Some(c) => c.1 == "mp4",
            None => self
                .containers_av
                .get(self.container_av.read(cx).selected())
                .is_some_and(|name| name == "mp4"),
        };

        let file_group = group("File")
            .child(
                row()
                    .child("Save as:")
                    .child(div().flex_1().min_w_0().child(self.file.clone()))
                    .child(
                        button("browse", "Browse...").on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.browse(cx)),
                        ),
                    ),
            )
            .child(
                row()
                    .flex_wrap()
                    .child(
                        checkbox("separate", "Separate file per segment", self.separate_files)
                            .tip("If checked, a separate video file will be created every time you pause and resume the recording.\nIf unchecked, all recorded segments will be combined into a single video file.")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.separate_files = !this.separate_files;
                                cx.notify();
                            })),
                    )
                    .child(
                        checkbox("timestamp", "Add timestamp", self.add_timestamp)
                            .tip("If checked, the current date and time will be appended to the file name automatically.\nIf the original file name is 'test.mkv', the video will be saved as 'test-YYYY-MM-DD_HH.MM.SS.mkv'.")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.add_timestamp = !this.add_timestamp;
                                cx.notify();
                            })),
                    ),
            )
            .child(labelled("Container:", self.with_other(&self.container, &self.container_av, container == CONTAINER_OTHER)))
            .when(mp4, |el| {
                el.child("Warning: This format will produce unreadable files if the recording is interrupted! Consider using MKV instead.")
            });

        let video_group = group("Video")
            .child(labelled("Codec:", self.with_other(&self.video_codec, &self.video_codec_av, video == VIDEO_OTHER)))
            .when(video != H264, |el| {
                el.child(labelled("Bit rate (in kbit/s):", self.video_kbit_rate.clone()))
            })
            .when(video == H264, |el| {
                el.child(labelled("Constant rate factor:", self.slider(cx)))
                    .child(labelled("Preset:", self.preset.clone()))
            })
            .when(video == VP8, |el| {
                el.child(labelled("CPU used:", self.cpu_used.clone()))
            })
            .when(video == VIDEO_OTHER, |el| {
                el.child(labelled("Custom options:", self.video_options.clone()))
            })
            .child(
                checkbox("skipping", "Allow frame skipping", self.frame_skipping)
                    .tip("If checked, the video encoder will be allowed to skip frames if the input frame rate is\nlower than the output frame rate. If not checked, input frames will be duplicated to fill the holes.\nThis increases the file size and CPU usage, but reduces the latency for live streams in some cases.\nIt shouldn't affect the appearance of the video.")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.frame_skipping = !this.frame_skipping;
                        cx.notify();
                    })),
            );

        let audio_group = self.audio.then(|| {
            group("Audio")
                .child(labelled("Codec:", self.with_other(&self.audio_codec, &self.audio_codec_av, audio == AUDIO_OTHER)))
                .when(audio != UNCOMPRESSED, |el| {
                    el.child(labelled("Bit rate (in kbit/s):", self.audio_kbit_rate.clone()))
                })
                .when(audio == AUDIO_OTHER, |el| {
                    el.child(labelled("Custom options:", self.audio_options.clone()))
                })
        });

        let contents = scroll_body("output")
            .child(div().flex_shrink_0().child(self.profiles.clone()))
            .child(file_group)
            .child(video_group)
            .children(audio_group);
        let footer = navigation(
            button("back", "← Back")
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OutputEvent::Back))),
            button("continue", "→ Continue").on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.proceed(window, cx)),
            ),
        );
        page(window, "SimpleScreenRecorder".into(), contents, footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_follows_the_container() {
        let mkv = ["mkv".to_string()];
        let mp4 = ["mp4".to_string()];
        assert_eq!(change_suffix("/a/b.MKV", &mkv, &mp4).as_deref(), Some("/a/b.mp4"));
        assert_eq!(change_suffix("/a/b.avi", &mkv, &mp4), None);
        assert_eq!(change_suffix("rtmp://host/live", &[], &mp4), None);
    }
}
