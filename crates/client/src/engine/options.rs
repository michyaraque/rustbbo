mod lent;
mod updates;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use platform::storage;
use render::Magnification;

pub use self::lent::{Lent, Switch};
pub use self::updates::{DownloadConsent, LookTime, Updates};
use super::keybinds::{Chord, Shortcut, Shortcuts};

const FILE: &str = "options";
const MIB: u64 = 1 << 20;
const NONE: &str = "none";
const SMALLEST_INTERFACE: (u32, u32) = (720, 400);
pub const FULL_VOLUME: u8 = 100;
const LARGEST_SCALE: u32 = 400;
pub const IMAGE_MEMORY: [u32; 8] = [64, 128, 192, 256, 384, 512, 768, 1024];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameLimit {
    Monitor,
    Fps(u32),
    Unlimited,
}

impl FrameLimit {
    pub const CHOICES: [FrameLimit; 7] =
        [Self::Monitor, Self::Fps(30), Self::Fps(60), Self::Fps(120), Self::Fps(144), Self::Fps(240), Self::Unlimited];

    fn encode(self) -> String {
        match self {
            Self::Monitor => "monitor".into(),
            Self::Fps(fps) => fps.to_string(),
            Self::Unlimited => "unlimited".into(),
        }
    }

    pub fn interval(self, monitor: Duration) -> Duration {
        match self {
            Self::Monitor => monitor,
            Self::Fps(fps) => Duration::from_secs(1) / fps.max(1),
            Self::Unlimited => Duration::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundRate {
    Unchanged,
    Fps(u32),
}

impl BackgroundRate {
    pub const CHOICES: [BackgroundRate; 4] = [Self::Unchanged, Self::Fps(30), Self::Fps(15), Self::Fps(5)];

    fn encode(self) -> String {
        match self {
            Self::Unchanged => "unchanged".into(),
            Self::Fps(fps) => fps.to_string(),
        }
    }

    pub fn at_most(self, fps: u32) -> Self {
        match self {
            Self::Unchanged => Self::Fps(fps),
            Self::Fps(chosen) => Self::Fps(chosen.min(fps)),
        }
    }

    pub fn interval(self, front: Duration) -> Duration {
        match self {
            Self::Unchanged => front,
            Self::Fps(fps) => front.max(Duration::from_secs(1) / fps.max(1)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceScale {
    Automatic,
    Percent(u32),
}

impl InterfaceScale {
    pub const CHOICES: [InterfaceScale; 8] = [
        Self::Automatic,
        Self::Percent(100),
        Self::Percent(125),
        Self::Percent(150),
        Self::Percent(175),
        Self::Percent(200),
        Self::Percent(300),
        Self::Percent(LARGEST_SCALE),
    ];

    fn encode(self) -> String {
        match self {
            Self::Automatic => "automatic".into(),
            Self::Percent(percent) => percent.to_string(),
        }
    }

    fn decode(value: &str) -> Option<Self> {
        match value {
            "1" => Some(Self::Percent(100)),
            "2" => Some(Self::Percent(200)),
            "3" => Some(Self::Percent(300)),
            "4" => Some(Self::Percent(LARGEST_SCALE)),
            _ => pick(&Self::CHOICES, Self::encode, value),
        }
    }

    fn sizes() -> impl DoubleEndedIterator<Item = u32> {
        Self::CHOICES.into_iter().filter_map(|scale| match scale {
            Self::Automatic => None,
            Self::Percent(percent) => Some(percent),
        })
    }

    fn largest((width, height): (u32, u32)) -> u32 {
        let room = (width * 100 / SMALLEST_INTERFACE.0).min(height * 100 / SMALLEST_INTERFACE.1);
        Self::sizes().rev().find(|&percent| percent <= room).unwrap_or(100)
    }

    pub fn available(window: (u32, u32)) -> &'static [Self] {
        const CHOICES: [InterfaceScale; 8] = InterfaceScale::CHOICES;
        let largest = Self::Percent(Self::largest(window));
        let end = CHOICES.iter().position(|&scale| scale == largest).map_or(CHOICES.len(), |last| last + 1);
        CHOICES.split_at(end).0
    }

    pub fn above(zoom: Magnification, window: (u32, u32)) -> Option<Self> {
        let largest = Self::largest(window);
        Self::sizes().find(|&percent| percent > zoom.in_percent() && percent <= largest).map(Self::Percent)
    }

    pub fn below(zoom: Magnification) -> Option<Self> {
        Self::sizes().rev().find(|&percent| percent < zoom.in_percent()).map(Self::Percent)
    }

    pub fn zoom(self, native: Magnification, window: (u32, u32)) -> Magnification {
        match self {
            Self::Automatic => native,
            Self::Percent(percent) => Magnification::percent(percent.min(Self::largest(window))),
        }
    }
}

pub const FULL_LIGHT: u8 = 100;
pub const LIGHT_STRENGTHS: [u8; 4] = [50, 75, FULL_LIGHT, 150];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomLighting {
    Off,
    Soft,
    Night,
}

impl RoomLighting {
    pub const ALL: [Self; 3] = [Self::Off, Self::Soft, Self::Night];

    pub fn tag(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Soft => "soft",
            Self::Night => "night",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lighting| lighting.tag() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsApi {
    Automatic,
    Vulkan,
    Dx12,
    Metal,
    OpenGl,
}

impl GraphicsApi {
    const ALL: [GraphicsApi; 5] = [Self::Automatic, Self::Vulkan, Self::Dx12, Self::Metal, Self::OpenGl];

    pub fn available() -> &'static [GraphicsApi] {
        if cfg!(target_family = "wasm") {
            &[Self::Automatic, Self::OpenGl]
        } else if cfg!(windows) {
            &[Self::Automatic, Self::Vulkan, Self::Dx12]
        } else if cfg!(target_os = "macos") {
            &[Self::Automatic]
        } else {
            &[Self::Automatic, Self::Vulkan, Self::OpenGl]
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Vulkan => "vulkan",
            Self::Dx12 => "dx12",
            Self::Metal => "metal",
            Self::OpenGl => "opengl",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Automatic),
            "gl" => Some(Self::OpenGl),
            _ => Self::ALL.into_iter().find(|api| api.tag() == name),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Automatic => "",
            Self::Vulkan => "Vulkan",
            Self::Dx12 => "DirectX 12",
            Self::Metal => "Metal",
            Self::OpenGl if cfg!(target_family = "wasm") => "WebGL",
            Self::OpenGl => "OpenGL",
        }
    }

    pub fn backends(self) -> wgpu::Backends {
        match self {
            Self::Automatic => wgpu::Backends::all(),
            Self::Vulkan => wgpu::Backends::VULKAN,
            Self::Dx12 => wgpu::Backends::DX12,
            Self::Metal => wgpu::Backends::METAL,
            Self::OpenGl => wgpu::Backends::GL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub fullscreen: bool,
    pub vsync: bool,
    pub frame_limit: FrameLimit,
    pub background_rate: BackgroundRate,
    pub scale: InterfaceScale,
    pub api: GraphicsApi,
    pub image_memory: u32,
    pub performance: bool,
    pub lighting: Option<RoomLighting>,
    pub light_strength: u8,
    pub avatar_volume: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            fullscreen: false,
            vsync: true,
            frame_limit: FrameLimit::Monitor,
            background_rate: BackgroundRate::Unchanged,
            scale: InterfaceScale::Automatic,
            api: GraphicsApi::Automatic,
            image_memory: 192,
            performance: false,
            lighting: None,
            light_strength: FULL_LIGHT,
            avatar_volume: false,
        }
    }
}

impl Display {
    pub fn image_bytes(&self) -> u64 {
        u64::from(self.image_memory) * MIB
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    pub volume: u8,
    pub mute_in_background: bool,
    pub device: Option<String>,
}

impl Default for Audio {
    fn default() -> Self {
        Self { volume: FULL_VOLUME, mute_in_background: false, device: None }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub display: Display,
    pub audio: Audio,
    pub click_through_avatars: bool,
    pub shortcuts: Shortcuts,
    pub updates: Updates,
    pub software_told: Option<String>,
    pub lights_told: bool,
    pub wired_style: Option<String>,
}

fn pick<T: Copy>(choices: &[T], encode: impl Fn(T) -> String, value: &str) -> Option<T> {
    choices.iter().copied().find(|&choice| encode(choice) == value)
}

fn line(out: &mut String, key: &str, value: impl std::fmt::Display) {
    let _ = writeln!(out, "{key}={value}");
}

impl Options {
    fn encode(&self) -> String {
        let Self { display, audio, click_through_avatars, shortcuts, updates, software_told, lights_told, wired_style } = self;
        let mut out = String::new();
        line(&mut out, "fullscreen", display.fullscreen);
        line(&mut out, "vsync", display.vsync);
        line(&mut out, "frame_limit", display.frame_limit.encode());
        line(&mut out, "background_rate", display.background_rate.encode());
        line(&mut out, "scale", display.scale.encode());
        line(&mut out, "graphics_api", display.api.tag());
        line(&mut out, "image_memory", display.image_memory);
        line(&mut out, "performance", display.performance);
        if let Some(lighting) = display.lighting {
            line(&mut out, "lighting", lighting.tag());
        }
        line(&mut out, "light_strength", display.light_strength);
        line(&mut out, "avatar_volume", display.avatar_volume);
        line(&mut out, "volume", audio.volume);
        line(&mut out, "mute_in_background", audio.mute_in_background);
        if let Some(device) = &audio.device {
            line(&mut out, "audio_device", device);
        }
        line(&mut out, "click_through_avatars", click_through_avatars);
        for shortcut in Shortcut::ALL {
            let chord = shortcuts.chord(shortcut).map_or_else(|| NONE.to_string(), |chord| chord.to_string());
            line(&mut out, &format!("shortcut.{}", shortcut.tag()), chord);
        }
        if let Some(name) = software_told {
            line(&mut out, "software_told", name);
        }
        if *lights_told {
            line(&mut out, "lights_told", lights_told);
        }
        if let Some(name) = wired_style {
            line(&mut out, "wired_style", name);
        }
        updates.encode(|key, value| line(&mut out, key, value));
        out
    }

    fn decode(text: &str) -> Self {
        let mut options = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            options.read(key, value);
        }
        options
    }

    fn read(&mut self, key: &str, value: &str) {
        let Self { display, audio, click_through_avatars, shortcuts, updates, software_told, lights_told, wired_style } = self;
        let on = value == "true";
        match key {
            "fullscreen" => display.fullscreen = on,
            "vsync" => display.vsync = on,
            "frame_limit" => display.frame_limit = pick(&FrameLimit::CHOICES, FrameLimit::encode, value).unwrap_or(display.frame_limit),
            "background_rate" => {
                display.background_rate = pick(&BackgroundRate::CHOICES, BackgroundRate::encode, value).unwrap_or(display.background_rate);
            }
            "scale" => display.scale = InterfaceScale::decode(value).unwrap_or(display.scale),
            "graphics_api" => display.api = GraphicsApi::ALL.into_iter().find(|api| api.tag() == value).unwrap_or(display.api),
            "image_memory" => {
                display.image_memory = pick(&IMAGE_MEMORY, |memory| memory.to_string(), value).unwrap_or(display.image_memory);
            }
            "performance" => display.performance = on,
            "lighting" => display.lighting = RoomLighting::named(value),
            "light_strength" => {
                display.light_strength = pick(&LIGHT_STRENGTHS, |strength| strength.to_string(), value).unwrap_or(display.light_strength);
            }
            "avatar_volume" => display.avatar_volume = on,
            "volume" => audio.volume = value.parse().map_or(audio.volume, |volume: u8| volume.min(FULL_VOLUME)),
            "mute_in_background" => audio.mute_in_background = on,
            "audio_device" => audio.device = Some(value.to_string()).filter(|device| !device.is_empty()),
            "software_told" => *software_told = Some(value.to_string()),
            "lights_told" => *lights_told = value == "true",
            "wired_style" => *wired_style = Some(value.to_string()),
            "click_through_avatars" => *click_through_avatars = on,
            _ => {
                if let Some(key) = key.strip_prefix("updates.") {
                    return updates.read(key, value);
                }
                let shortcut = key.strip_prefix("shortcut.").and_then(|tag| Shortcut::ALL.into_iter().find(|s| s.tag() == tag));
                if let Some(shortcut) = shortcut {
                    shortcuts.set(shortcut, Chord::parse(value));
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct OptionsFile {
    dir: Option<PathBuf>,
    stored: Options,
}

impl OptionsFile {
    pub fn load(dir: Option<&Path>) -> (Self, Options) {
        let options = storage::read(dir, FILE).map_or_else(Options::default, |text| Options::decode(&text));
        (Self { dir: dir.map(Path::to_path_buf), stored: options.clone() }, options)
    }

    pub fn store(&mut self, options: &Options) {
        if self.stored == *options {
            return;
        }
        self.stored.clone_from(options);
        storage::save(self.dir.as_deref(), FILE, options.encode());
    }
}

#[cfg(test)]
mod tests {
    use super::super::keybinds::{Key, Mods};
    use super::*;

    #[test]
    fn options_survive_a_round_trip() {
        let mut shortcuts = Shortcuts::default();
        shortcuts.set(Shortcut::Catalog, Chord::pressed(Key::Char('='), Mods { ctrl: true, ..Mods::default() }));
        shortcuts.set(Shortcut::Fullscreen, None);
        let options = Options {
            display: Display {
                fullscreen: true,
                vsync: false,
                frame_limit: FrameLimit::Fps(120),
                background_rate: BackgroundRate::Fps(5),
                scale: InterfaceScale::Percent(150),
                api: GraphicsApi::Vulkan,
                image_memory: 512,
                performance: true,
                lighting: Some(RoomLighting::Night),
                light_strength: 150,
                avatar_volume: true,
            },
            audio: Audio { volume: 40, mute_in_background: true, device: Some("Speakers = front".into()) },
            click_through_avatars: true,
            shortcuts,
            updates: Updates {
                look: LookTime::OnRequest,
                download: DownloadConsent::Automatic,
                keep_previous: false,
                skipped: Some(platform::update::Version::new(1, 2, 3)),
                looked_ms: Some(1_000_000_000_000),
            },
            software_told: Some("llvmpipe".into()),
            lights_told: true,
            wired_style: Some("rose illumina".into()),
        };
        assert_eq!(Options::decode(&options.encode()), options);
        assert_eq!(Options::decode(&Options::default().encode()), Options::default());
    }

    #[test]
    fn unknown_values_keep_the_defaults() {
        let text = "frame_limit=77\nscale=9\nimage_memory=5\ngraphics_api=other\nvolume=250\nnothing\nfoo=bar";
        assert_eq!(Options::decode(text), Options::default());
    }

    #[test]
    fn a_fixed_scale_always_leaves_room_for_the_interface() {
        let shown = |scale: InterfaceScale, window| scale.zoom(Magnification::percent(150), window).in_percent();
        assert_eq!(shown(InterfaceScale::Percent(300), (1280, 800)), 175);
        assert_eq!(shown(InterfaceScale::Percent(300), (1920, 1080)), 200);
        assert_eq!(shown(InterfaceScale::Percent(400), (3840, 2160)), 400);
        assert_eq!(shown(InterfaceScale::Percent(200), (0, 0)), 100);
        assert_eq!(shown(InterfaceScale::Automatic, (1280, 800)), 150);
        assert_eq!(InterfaceScale::available((1280, 800)).last(), Some(&InterfaceScale::Percent(175)));
    }

    #[test]
    fn the_shortcuts_go_to_the_next_size_from_any_other() {
        let from = Magnification::percent(133);
        assert_eq!(InterfaceScale::above(from, (1920, 1080)), Some(InterfaceScale::Percent(150)));
        assert_eq!(InterfaceScale::below(from), Some(InterfaceScale::Percent(125)));
        assert_eq!(InterfaceScale::above(Magnification::percent(200), (1920, 1080)), None);
        assert_eq!(InterfaceScale::below(Magnification::default()), None);
    }

    #[test]
    fn the_sizes_saved_as_whole_times_are_still_read() {
        assert_eq!(["1", "2", "150", "9"].map(InterfaceScale::decode), [100, 200, 150, 0].map(|percent| (percent > 0).then_some(InterfaceScale::Percent(percent))));
    }

    #[test]
    fn the_background_never_runs_faster_than_the_front() {
        let front = Duration::from_millis(100);
        assert_eq!(BackgroundRate::Unchanged.interval(front), front);
        assert_eq!(BackgroundRate::Fps(30).interval(front), front);
        assert_eq!(BackgroundRate::Fps(5).interval(front), Duration::from_millis(200));
        assert_eq!(FrameLimit::Unlimited.interval(front), Duration::ZERO);
        assert_eq!(FrameLimit::Fps(50).interval(front), Duration::from_millis(20));
    }
}
