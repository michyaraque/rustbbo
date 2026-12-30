use proto::messages::{BubbleWidth, ChatMode, ScrollSpeed};
use render::Magnification;

use super::account::Account;
use super::config::Config;
use super::controls::{Access, Button, Choice, Control, KeyLook, Line, Page, Segments, Slider};
use super::preferences::{Preferences, UiFlag};
use super::place::Section;
use super::texts::{Entry, Texts};
use super::updates::UpdateState;
use crate::engine::keybinds::Shortcut;
use crate::engine::options::{BackgroundRate, FULL_VOLUME, FrameLimit, GraphicsApi, IMAGE_MEMORY, InterfaceScale, LIGHT_STRENGTHS, Lent, Options, RoomLighting, Switch};
use crate::modules::game_chat::translate::engine::{Language, Settings as Translation};
use crate::modules::game_sound::Volumes;

pub const KEYBOARD_LAYOUTS: [&str; 3] = ["QWERTY", "AZERTY", "QWERTZ"];
const CAMERA_FOLLOW: &str = "room.camera.follow_user";
const WIRED_WARNING: &str = "wired.ui.safety.ignore.enabled";
const WORD_FILTER: &str = "user.custom.filter.enabled";

pub fn word_filter_enabled(config: &Config) -> bool {
    config.flag(WORD_FILTER)
}

pub struct Model<'a> {
    pub texts: &'static Texts,
    pub config: Config<'a>,
    pub options: &'a Options,
    pub preferences: &'a Preferences,
    pub lent: Lent,
    pub volumes: Volumes,
    pub translation: Translation,
    pub account: &'a Account,
    pub devices: &'a [String],
    pub binding: Option<Shortcut>,
    pub refresh_hz: Option<u32>,
    pub window: (u32, u32),
    pub native_zoom: Magnification,
    pub camera: Access,
    pub phone: PhoneRow,
    pub update: UpdateState,
    pub lighting: RoomLighting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneRow {
    Shown,
    Hidden,
}

fn position<T: PartialEq>(choices: &[T], value: &T) -> usize {
    choices.iter().position(|choice| choice == value).unwrap_or(0)
}

pub fn native_name(language: Language) -> &'static str {
    match language {
        Language::German => "Deutsch",
        Language::English => "English",
        Language::Spanish => "Español",
        Language::Finnish => "Suomi",
        Language::French => "Français",
        Language::Italian => "Italiano",
        Language::Dutch => "Nederlands",
        Language::Polish => "Polski",
        Language::Portuguese => "Português",
        Language::Russian => "Русский",
        Language::Swedish => "Svenska",
        Language::Turkish => "Türkçe",
    }
}

pub fn setting(entry: Entry, control: Control) -> Line {
    guarded(entry, control, Access::Open)
}

fn guarded(entry: Entry, control: Control, access: Access) -> Line {
    Line::Setting { title: entry.title.into(), detail: entry.detail.into(), control, access }
}

pub fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

fn fps(rate: u32) -> String {
    format!("{rate} FPS")
}

impl Model<'_> {
    pub fn lines(&self, page: Page) -> Vec<Line> {
        match page {
            Page::Graphics => self.graphics(),
            Page::Sound => self.sound(),
            Page::Chat => self.chat(),
            Page::Controls => self.controls(),
            Page::Room => self.room(),
            Page::Privacy => self.privacy(),
            Page::Account => self.account(),
            Page::Updates => super::updates::lines(self.texts.updates, &self.options.updates, self.update),
        }
    }

    fn graphics(&self) -> Vec<Line> {
        let (texts, display) = (self.texts, self.options.display);
        let limits = FrameLimit::CHOICES.map(|limit| match (limit, self.refresh_hz) {
            (FrameLimit::Monitor, Some(hz)) => format!("{} ({hz} Hz)", texts.monitor),
            (FrameLimit::Monitor, None) => texts.monitor.into(),
            (FrameLimit::Fps(rate), _) => fps(rate),
            (FrameLimit::Unlimited, _) => texts.unlimited.into(),
        });
        let rates = BackgroundRate::CHOICES.map(|rate| match rate {
            BackgroundRate::Unchanged => texts.unchanged.into(),
            BackgroundRate::Fps(rate) => fps(rate),
        });
        let sizes = InterfaceScale::available(self.window);
        let scales = sizes.iter().map(|scale| match scale {
            InterfaceScale::Automatic => format!("{} ({} %)", texts.automatic, self.native_zoom.in_percent()),
            InterfaceScale::Percent(percent) => format!("{percent} %"),
        });
        let apis = GraphicsApi::available();
        let mut lines = vec![
            Line::Section(Section::Screen, texts.screen),
            setting(
                texts.window_mode,
                Control::Menu {
                    choice: Choice::WindowMode,
                    items: strings(&[texts.windowed, texts.fullscreen]),
                    selected: usize::from(display.fullscreen),
                },
            ),
            setting(texts.vsync, self.switch(Switch::Vsync, display.vsync)),
            setting(
                texts.frame_limit,
                Control::Menu {
                    choice: Choice::FrameLimit,
                    items: limits.into(),
                    selected: position(&FrameLimit::CHOICES, &display.frame_limit),
                },
            ),
            setting(
                texts.background_rate,
                Control::Menu {
                    choice: Choice::BackgroundRate,
                    items: rates.into(),
                    selected: position(&BackgroundRate::CHOICES, &display.background_rate),
                },
            ),
            Line::Section(Section::Interface, texts.interface),
            setting(
                texts.scale,
                Control::Menu {
                    choice: Choice::InterfaceScale,
                    items: scales.collect(),
                    selected: sizes.iter().position(|&scale| scale == display.scale).unwrap_or(sizes.len() - 1),
                },
            ),
            Line::Section(Section::Lighting, texts.lighting),
            setting(
                texts.room_lights,
                Control::Menu {
                    choice: Choice::RoomLights,
                    items: strings(&texts.room_light_modes),
                    selected: position(&RoomLighting::ALL, &self.lighting),
                },
            ),
            guarded(
                texts.light_strength,
                Control::Slider {
                    slider: Slider::LightStrength,
                    position: position(&LIGHT_STRENGTHS, &display.light_strength) as f32 / (LIGHT_STRENGTHS.len() - 1) as f32,
                    label: format!("{} %", display.light_strength),
                },
                Access::open_if(self.lighting != RoomLighting::Off),
            ),
            Line::Section(Section::Avatars, texts.avatars),
            setting(texts.avatar_volume, self.switch(Switch::AvatarVolume, display.avatar_volume)),
            Line::Section(Section::Performance, texts.performance),
        ];
        if apis.len() > 1 {
            let items = apis.iter().map(|&api| if api == GraphicsApi::Automatic { texts.automatic } else { api.name() }.to_string());
            lines.push(setting(
                texts.graphics_api,
                Control::Menu { choice: Choice::GraphicsApi, items: items.collect(), selected: position(apis, &display.api) },
            ));
        }
        lines.push(setting(
            texts.image_memory,
            Control::Slider {
                slider: Slider::ImageMemory,
                position: position(&IMAGE_MEMORY, &display.image_memory) as f32 / (IMAGE_MEMORY.len() - 1) as f32,
                label: format!("{} MB", display.image_memory),
            },
        ));
        lines.push(setting(texts.performance_panel, self.switch(Switch::Performance, display.performance)));
        lines
    }

    fn volume(&self, entry: Entry, slider: Slider, value: f32) -> Line {
        let percent = (value * f32::from(FULL_VOLUME)).round() as i32;
        let label = if percent == 0 { self.texts.silence.into() } else { format!("{percent} %") };
        setting(entry, Control::Slider { slider, position: value, label })
    }

    fn sound(&self) -> Vec<Line> {
        let (texts, audio, volumes) = (self.texts, &self.options.audio, self.volumes);
        let mut devices = vec![texts.default_device.to_string()];
        devices.extend_from_slice(self.devices);
        let selected = audio.device.as_ref().map_or(0, |device| position(&devices, device));
        vec![
            Line::Section(Section::Volume, texts.volume),
            self.volume(texts.volume_general, Slider::General, f32::from(audio.volume) / f32::from(FULL_VOLUME)),
            self.volume(texts.volume_interface, Slider::Interface, volumes.generic),
            self.volume(texts.volume_furni, Slider::Furni, volumes.furni),
            self.volume(texts.volume_trax, Slider::Trax, volumes.trax),
            self.volume(texts.volume_wired, Slider::Wired, volumes.samples),
            Line::Section(Section::Behaviour, texts.behaviour),
            setting(texts.mute_in_background, self.switch(Switch::MuteInBackground, audio.mute_in_background)),
            setting(texts.audio_device, Control::Menu { choice: Choice::AudioDevice, items: devices, selected }),
        ]
    }

    fn chat(&self) -> Vec<Line> {
        let (texts, chat, translation) = (self.texts, self.preferences.chat, self.translation);
        let translating = Access::open_if(self.lent.of(Switch::Translator).unwrap_or(translation.enabled));
        let languages = || Language::ALL.map(|language| native_name(language).to_string()).to_vec();
        let segments = |segments, labels: &[&str; 3], selected| Control::Segments {
            segments,
            labels: strings(labels),
            selected,
            available: labels.len(),
        };
        vec![
            Line::Section(Section::Bubbles, texts.bubbles),
            setting(
                texts.chat_mode,
                Control::Menu {
                    choice: Choice::ChatMode,
                    items: strings(&[texts.free_flow, texts.line_by_line]),
                    selected: usize::from(chat.mode == ChatMode::LineByLine),
                },
            ),
            setting(texts.bubble_width, segments(Segments::BubbleWidth, &texts.widths, position(&BUBBLE_WIDTHS, &chat.bubble_width))),
            setting(texts.scroll_speed, segments(Segments::ScrollSpeed, &texts.speeds, position(&SCROLL_SPEEDS, &chat.scroll_speed))),
            Line::Section(Section::Translation, texts.translation),
            setting(texts.translator, self.switch(Switch::Translator, translation.enabled)),
            guarded(texts.incoming, self.switch(Switch::Incoming, translation.incoming), translating),
            guarded(
                texts.read,
                Control::Menu { choice: Choice::ReadLanguage, items: languages(), selected: translation.read.index() },
                translating,
            ),
            guarded(texts.outgoing, self.switch(Switch::Outgoing, translation.outgoing), translating),
            guarded(
                texts.send,
                Control::Menu { choice: Choice::SendLanguage, items: languages(), selected: translation.send.index() },
                translating,
            ),
        ]
    }

    fn controls(&self) -> Vec<Line> {
        let texts = self.texts;
        let mut lines = vec![
            Line::Section(Section::Keyboard, texts.keyboard),
            setting(
                texts.keyboard_layout,
                Control::Menu {
                    choice: Choice::KeyboardLayout,
                    items: strings(&KEYBOARD_LAYOUTS),
                    selected: usize::try_from(self.preferences.keyboard_layout).unwrap_or(0),
                },
            ),
            Line::Section(Section::Shortcuts, texts.shortcuts),
        ];
        lines.extend(Shortcut::ALL.into_iter().zip(texts.shortcut).map(|(shortcut, entry)| {
            let (label, look) = match self.options.shortcuts.chord(shortcut) {
                _ if self.binding == Some(shortcut) => (texts.press_key.into(), KeyLook::Waiting),
                Some(chord) => (chord.to_string(), KeyLook::Bound),
                None => (texts.unbound.into(), KeyLook::Unbound),
            };
            setting(entry, Control::Key { shortcut, label, look })
        }));
        lines
    }

    fn switch(&self, switch: Switch, own: bool) -> Control {
        Control::Switch { switch, on: self.lent.of(switch).unwrap_or(own) }
    }

    fn room(&self) -> Vec<Line> {
        let texts = self.texts;
        let mut lines = vec![Line::Section(Section::Avatars, texts.avatars)];
        if self.config.flag(CAMERA_FOLLOW) {
            let follows = self.switch(Switch::CameraFollow, !self.preferences.camera_follow_disabled);
            lines.push(guarded(texts.camera_follow, follows, self.camera));
        }
        lines.push(setting(texts.click_through, self.switch(Switch::ClickThrough, self.options.click_through_avatars)));
        if self.config.flag_unless_unset(WIRED_WARNING) {
            let warns = !self.preferences.has_flag(UiFlag::WiredWarningIgnored);
            lines.extend([Line::Section(Section::Wired, texts.wired), setting(texts.wired_warning, self.switch(Switch::WiredWarning, warns))]);
        }
        lines
    }

    fn privacy(&self) -> Vec<Line> {
        let texts = self.texts;
        vec![
            Line::Section(Section::Friends, texts.friends),
            setting(texts.invites, self.switch(Switch::Invites, !self.preferences.room_invites_ignored)),
            setting(
                texts.online,
                Control::Menu {
                    choice: Choice::OnlineNotice,
                    items: strings(&texts.online_choices),
                    selected: usize::try_from(self.preferences.online_indicator.wire()).unwrap_or(0),
                },
            ),
        ]
    }

    fn account(&self) -> Vec<Line> {
        let (texts, account) = (self.texts, self.account);
        let button = |button, label| Control::Button { button, label };
        let mut lines = vec![Line::Section(Section::Session, texts.session), setting(texts.log_out, button(Button::LogOut, texts.log_out_button))];
        if self.phone == PhoneRow::Shown && !account.phone_reset {
            lines.push(setting(texts.phone, button(Button::VerifyPhone, texts.phone_button)));
        }
        lines.push(Line::Section(Section::Accounts, texts.accounts));
        let plain = |title: &str, detail: &str| Line::Setting {
            title: title.into(),
            detail: detail.into(),
            control: Control::None,
            access: Access::Open,
        };
        match account.linked.as_deref() {
            None => lines.push(plain(texts.accounts_loading, "")),
            Some([]) => lines.push(plain(texts.accounts_none.title, texts.accounts_none.detail)),
            Some(linked) => lines.extend(linked.iter().enumerate().map(|(index, linked)| Line::Setting {
                title: linked.provider.name().into(),
                detail: linked.email.clone(),
                control: button(Button::Unlink(index), texts.unlink),
                access: Access::open_if(account.can_unlink()),
            })),
        }
        if let Some(status) = account.status {
            lines.push(plain(status, ""));
        }
        if word_filter_enabled(&self.config) {
            lines.extend([Line::Section(Section::Words, texts.words), setting(texts.add_word, Control::Word { label: texts.add })]);
            lines.extend(account.words.iter().enumerate().map(|(index, word)| Line::Setting {
                title: word.clone(),
                detail: String::new(),
                control: button(Button::RemoveWord(index), texts.remove),
                access: Access::Open,
            }));
        }
        lines
    }
}

pub const BUBBLE_WIDTHS: [BubbleWidth; 3] = [BubbleWidth::Thin, BubbleWidth::Normal, BubbleWidth::Wide];
pub const SCROLL_SPEEDS: [ScrollSpeed; 3] = [ScrollSpeed::Slow, ScrollSpeed::Normal, ScrollSpeed::Fast];

#[cfg(test)]
mod tests {
    use super::super::texts;
    use super::*;
    use crate::session::phone::PhoneVerification;
    use assets::gamedata::Variables;

    fn lines(page: Page, variables: &str, account: &Account, options: &Options) -> Vec<Line> {
        let variables = Variables::parse(variables);
        let model = Model {
            texts: texts::for_hotel(None),
            config: Config::new(&variables),
            options,
            preferences: &Preferences::default(),
            lent: Lent::default(),
            volumes: Volumes { generic: 0.0, furni: 0.5, trax: 1.0, samples: 1.0 },
            translation: Translation::for_hotel(None),
            account,
            devices: &["Speakers".to_string()],
            binding: Some(Shortcut::Catalog),
            refresh_hz: Some(144),
            window: (1920, 1080),
            native_zoom: Magnification::percent(150),
            camera: Access::Locked,
            update: UpdateState::default(),
            lighting: options.display.lighting.unwrap_or(RoomLighting::Soft),
            phone: if PhoneVerification::default().can_restart(&variables) { PhoneRow::Shown } else { PhoneRow::Hidden },
        };
        model.lines(page)
    }

    fn page(page: Page, variables: &str) -> Vec<Line> {
        lines(page, variables, &Account::default(), &Options::default())
    }

    fn controls(lines: &[Line]) -> Vec<&Control> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Setting { control, .. } => Some(control),
                Line::Section(..) => None,
            })
            .collect()
    }

    #[test]
    fn the_monitor_and_the_largest_scale_come_from_the_screen() {
        let lines = page(Page::Graphics, "");
        let controls = controls(&lines);
        assert!(matches!(controls[2], Control::Menu { items, .. } if items[0] == "Monitor (144 Hz)"));
        let Control::Menu { items, selected: 0, .. } = &controls[4] else { panic!("{:?}", controls[4]) };
        assert_eq!((items[0].as_str(), items.last().map(String::as_str)), ("Automatic (150 %)", Some("200 %")));
    }

    #[test]
    fn the_strength_of_the_lights_is_locked_while_they_are_off() {
        let access = |lighting| {
            let mut options = Options::default();
            options.display.lighting = Some(lighting);
            let lines = lines(Page::Graphics, "", &Account::default(), &options);
            lines.into_iter().find_map(|line| match line {
                Line::Setting { control: Control::Slider { slider: Slider::LightStrength, .. }, access, .. } => Some(access),
                _ => None,
            })
        };
        assert_eq!((access(RoomLighting::Off), access(RoomLighting::Night)), (Some(Access::Locked), Some(Access::Open)));
    }

    #[test]
    fn the_avatars_have_volume_only_when_the_player_asks() {
        let is_on = |options: &Options| {
            let lines = lines(Page::Graphics, "", &Account::default(), options);
            controls(&lines).into_iter().find_map(|control| match control {
                Control::Switch { switch: Switch::AvatarVolume, on } => Some(*on),
                _ => None,
            })
        };
        let mut options = Options::default();
        assert_eq!(is_on(&options), Some(false));
        options.display.avatar_volume = true;
        assert_eq!(is_on(&options), Some(true));
    }

    #[test]
    fn silent_volumes_say_so_and_an_unknown_device_falls_back() {
        let mut options = Options::default();
        options.audio.device = Some("Gone".into());
        let lines = lines(Page::Sound, "", &Account::default(), &options);
        let controls = controls(&lines);
        assert!(matches!(controls[1], Control::Slider { label, .. } if label == "Muted"));
        assert!(matches!(controls[2], Control::Slider { label, .. } if label == "50 %"));
        assert!(matches!(controls[6], Control::Menu { selected: 0, items, .. } if items.len() == 2));
    }

    #[test]
    fn hotel_flags_decide_which_rows_exist() {
        assert_eq!(controls(&page(Page::Room, "")).len(), 2);
        assert_eq!(controls(&page(Page::Room, "room.camera.follow_user=true")).len(), 3);
        assert_eq!(controls(&page(Page::Room, "wired.ui.safety.ignore.enabled=false")).len(), 1);
        assert_eq!(controls(&page(Page::Account, "")).len(), 2);
        assert_eq!(controls(&page(Page::Account, "user.custom.filter.enabled=true")).len(), 3);
        assert_eq!(controls(&page(Page::Account, "sms.identity.verification.enabled=true\nphone.collection.status=2")).len(), 3);
    }

    #[test]
    fn the_translator_locks_its_rows_until_it_is_on() {
        let locked = page(Page::Chat, "").iter().filter(|line| matches!(line, Line::Setting { access: Access::Locked, .. })).count();
        assert_eq!(locked, 4);
    }

    #[test]
    fn a_shortcut_waits_for_its_key() {
        let lines = page(Page::Controls, "");
        let looks: Vec<KeyLook> = controls(&lines)
            .into_iter()
            .filter_map(|control| match control {
                Control::Key { look, .. } => Some(*look),
                _ => None,
            })
            .collect();
        assert_eq!(looks[..4], [KeyLook::Bound, KeyLook::Bound, KeyLook::Bound, KeyLook::Unbound]);
        assert_eq!(looks[5], KeyLook::Waiting);
    }
}
