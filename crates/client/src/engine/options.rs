mod updates;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use platform::storage;

pub use self::updates::{DownloadConsent, LookTime, Updates};
use super::keybinds::{Chord, Shortcut, Shortcuts};

const FILE: &str = "options";
const MIB: u64 = 1 << 20;
const NONE: &str = "none";
const SMALLEST_INTERFACE: (u32, u32) = (720, 400);
pub const FULL_VOLUME: u8 = 100;
pub const LARGEST_SCALE: u32 = 4;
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

    /// The slowest of this and so many.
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
    Times(u32),
}

impl InterfaceScale {
    pub const CHOICES: [InterfaceScale; 5] = [Self::Automatic, Self::Times(1), Self::Times(2), Self::Times(3), Self::Times(4)];

    fn encode(self) -> String {
        match self {
            Self::Automatic => "automatic".into(),
            Self::Times(times) => times.to_string(),
        }
    }

    pub fn largest(window: (u32, u32)) -> u32 {
        (window.0 / SMALLEST_INTERFACE.0).min(window.1 / SMALLEST_INTERFACE.1).clamp(1, LARGEST_SCALE)
    }

    pub fn zoom(self, native: u32, window: (u32, u32)) -> u32 {
        match self {
            Self::Automatic => native.max(1),
            Self::Times(times) => times.clamp(1, Self::largest(window)),
        }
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
}

fn pick<T: Copy>(choices: &[T], encode: impl Fn(T) -> String, value: &str) -> Option<T> {
    choices.iter().copied().find(|&choice| encode(choice) == value)
}

fn line(out: &mut String, key: &str, value: impl std::fmt::Display) {
    let _ = writeln!(out, "{key}={value}");
}

impl Options {
    fn encode(&self) -> String {
        let Self { display, audio, click_through_avatars, shortcuts, updates, software_told } = self;
        let mut out = String::new();
        line(&mut out, "fullscreen", display.fullscreen);
        line(&mut out, "vsync", display.vsync);
        line(&mut out, "frame_limit", display.frame_limit.encode());
        line(&mut out, "background_rate", display.background_rate.encode());
        line(&mut out, "scale", display.scale.encode());
        line(&mut out, "graphics_api", display.api.tag());
        line(&mut out, "image_memory", display.image_memory);
        line(&mut out, "performance", display.performance);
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
        let Self { display, audio, click_through_avatars, shortcuts, updates, software_told } = self;
        let on = value == "true";
        match key {
            "fullscreen" => display.fullscreen = on,
            "vsync" => display.vsync = on,
            "frame_limit" => display.frame_limit = pick(&FrameLimit::CHOICES, FrameLimit::encode, value).unwrap_or(display.frame_limit),
            "background_rate" => {
                display.background_rate = pick(&BackgroundRate::CHOICES, BackgroundRate::encode, value).unwrap_or(display.background_rate);
            }
            "scale" => display.scale = pick(&InterfaceScale::CHOICES, InterfaceScale::encode, value).unwrap_or(display.scale),
            "graphics_api" => display.api = GraphicsApi::ALL.into_iter().find(|api| api.tag() == value).unwrap_or(display.api),
            "image_memory" => {
                display.image_memory = pick(&IMAGE_MEMORY, |memory| memory.to_string(), value).unwrap_or(display.image_memory);
            }
            "performance" => display.performance = on,
            "volume" => audio.volume = value.parse().map_or(audio.volume, |volume: u8| volume.min(FULL_VOLUME)),
            "mute_in_background" => audio.mute_in_background = on,
            "audio_device" => audio.device = Some(value.to_string()).filter(|device| !device.is_empty()),
            "software_told" => *software_told = Some(value.to_string()),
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
                scale: InterfaceScale::Times(2),
                api: GraphicsApi::Vulkan,
                image_memory: 512,
                performance: true,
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
        assert_eq!(InterfaceScale::Times(3).zoom(1, (1280, 800)), 1);
        assert_eq!(InterfaceScale::Times(3).zoom(1, (1920, 1080)), 2);
        assert_eq!(InterfaceScale::Times(4).zoom(1, (3840, 2160)), 4);
        assert_eq!(InterfaceScale::Automatic.zoom(2, (1280, 800)), 2);
        assert_eq!(InterfaceScale::Automatic.zoom(0, (0, 0)), 1);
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
