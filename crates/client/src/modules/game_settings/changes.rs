use proto::messages::{ChatMode, ChatPreferences, OnlineIndicator};

use super::controls::{Choice, Page, Segments, Slider, Switch};
use super::lines::{BUBBLE_WIDTHS, SCROLL_SPEEDS};
use super::preferences::UiFlag;
use crate::engine::keybinds::Shortcuts;
use crate::engine::options::{
    Audio, BackgroundRate, Display, DownloadConsent, FULL_VOLUME, FrameLimit, GraphicsApi, IMAGE_MEMORY, InterfaceScale, LookTime, Updates,
};
use crate::host::{Ctx, Event, OptOut};
use crate::modules::game_chat::translate::engine::{Language, Settings as Translation};
use crate::modules::game_sound::{SoundRequest, Volumes};

const FULL_VOLUMES: Volumes = Volumes { generic: 1.0, furni: 1.0, trax: 1.0, samples: 1.0 };

fn set_chat(ctx: &mut Ctx, wanted: ChatPreferences) {
    if ctx.state.preferences.chat != wanted {
        ctx.state.preferences.chat = wanted;
        ctx.send("SetChatPreferences", |w| wanted.write(w));
    }
}

fn set_ui_flag(ctx: &mut Ctx, flag: UiFlag, on: bool) {
    if let Some(flags) = ctx.state.preferences.set_flag(flag, on) {
        ctx.send("SetUIFlags", |w| {
            w.int(flags);
        });
    }
}

fn set_keyboard_layout(ctx: &mut Ctx, layout: i32) {
    if ctx.state.preferences.keyboard_layout != layout {
        ctx.state.preferences.keyboard_layout = layout;
        ctx.send("SetKeyboardLayout", |w| {
            w.int(layout);
        });
    }
}

fn set_online_notice(ctx: &mut Ctx, indicator: OnlineIndicator) {
    if ctx.state.preferences.online_indicator != indicator {
        ctx.state.preferences.online_indicator = indicator;
        ctx.send("SetOnlineIndicatorPreference", |w| {
            w.int(indicator.wire());
        });
    }
}

fn ignore_invites(ctx: &mut Ctx, ignored: bool) {
    if ctx.state.preferences.room_invites_ignored != ignored {
        ctx.state.preferences.room_invites_ignored = ignored;
        ctx.send("SetIgnoreRoomInvites", |w| {
            w.bool(ignored);
        });
    }
}

fn disable_camera_follow(ctx: &mut Ctx, disabled: bool) {
    if ctx.state.preferences.camera_follow_disabled != disabled && !ctx.state.cinematic.controls_camera() {
        ctx.state.preferences.camera_follow_disabled = disabled;
        ctx.send("SetRoomCameraPreferences", |w| {
            w.bool(disabled);
        });
    }
}

fn translate(ctx: &mut Ctx, change: impl FnOnce(&mut Translation)) {
    let mut settings = ctx.state.translation.settings();
    change(&mut settings);
    ctx.state.translation.apply(settings);
}

pub fn ignore_wired_warning(ctx: &mut Ctx) {
    set_ui_flag(ctx, UiFlag::WiredWarningIgnored, true);
}

pub fn choose(ctx: &mut Ctx, choice: Choice, index: usize, devices: &[String]) {
    let updates = &mut ctx.state.options.updates;
    let display = &mut ctx.state.options.display;
    match choice {
        Choice::WindowMode => display.fullscreen = index == 1,
        Choice::FrameLimit => display.frame_limit = FrameLimit::CHOICES.get(index).copied().unwrap_or(display.frame_limit),
        Choice::BackgroundRate => {
            display.background_rate = BackgroundRate::CHOICES.get(index).copied().unwrap_or(display.background_rate);
        }
        Choice::GraphicsApi => display.api = GraphicsApi::available().get(index).copied().unwrap_or(display.api),
        Choice::AudioDevice => ctx.state.options.audio.device = index.checked_sub(1).and_then(|index| devices.get(index)).cloned(),
        Choice::ChatMode => {
            let mode = if index == 1 { ChatMode::LineByLine } else { ChatMode::FreeFlow };
            set_chat(ctx, ChatPreferences { mode, ..ctx.state.preferences.chat });
        }
        Choice::ReadLanguage => translate(ctx, |settings| settings.read = Language::from_index(index).unwrap_or(settings.read)),
        Choice::SendLanguage => translate(ctx, |settings| settings.send = Language::from_index(index).unwrap_or(settings.send)),
        Choice::KeyboardLayout => set_keyboard_layout(ctx, index as i32),
        Choice::OnlineNotice => set_online_notice(ctx, OnlineIndicator::from_wire(index as i32)),
        Choice::UpdateLook => updates.look = LookTime::CHOICES.get(index).copied().unwrap_or(updates.look),
        Choice::UpdateDownload => updates.download = DownloadConsent::CHOICES.get(index).copied().unwrap_or(updates.download),
    }
}

pub fn pick_segment(ctx: &mut Ctx, segments: Segments, index: usize) {
    let chat = ctx.state.preferences.chat;
    match segments {
        Segments::Scale => {
            let largest = InterfaceScale::largest(ctx.state.screen.window) as usize;
            if let Some(&scale) = InterfaceScale::CHOICES.get(index).filter(|_| index <= largest) {
                ctx.state.options.display.scale = scale;
            }
        }
        Segments::BubbleWidth => {
            if let Some(&bubble_width) = BUBBLE_WIDTHS.get(index) {
                set_chat(ctx, ChatPreferences { bubble_width, ..chat });
            }
        }
        Segments::ScrollSpeed => {
            if let Some(&scroll_speed) = SCROLL_SPEEDS.get(index) {
                set_chat(ctx, ChatPreferences { scroll_speed, ..chat });
            }
        }
    }
}

pub fn flip(ctx: &mut Ctx, switch: Switch) {
    let options = &mut ctx.state.options;
    match switch {
        Switch::Vsync => options.display.vsync = !options.display.vsync,
        Switch::Performance => options.display.performance = !options.display.performance,
        Switch::MuteInBackground => options.audio.mute_in_background = !options.audio.mute_in_background,
        Switch::ClickThrough => options.click_through_avatars = !options.click_through_avatars,
        Switch::KeepPrevious => options.updates.keep_previous = !options.updates.keep_previous,
        Switch::Translator => translate(ctx, |settings| settings.enabled = !settings.enabled),
        Switch::Incoming => translate(ctx, |settings| settings.incoming = !settings.incoming),
        Switch::Outgoing => translate(ctx, |settings| settings.outgoing = !settings.outgoing),
        Switch::CameraFollow => disable_camera_follow(ctx, !ctx.state.preferences.camera_follow_disabled),
        Switch::Invites => ignore_invites(ctx, !ctx.state.preferences.room_invites_ignored),
        Switch::WiredWarning if ctx.state.preferences.has_flag(UiFlag::WiredWarningIgnored) => {
            set_ui_flag(ctx, UiFlag::WiredWarningIgnored, false);
        }
        Switch::WiredWarning => ctx.emit(Event::WiredWarningOptOut(OptOut::Ask)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Moving,
    Settled,
}

fn step(position: f32, steps: usize) -> usize {
    (position.clamp(0.0, 1.0) * (steps - 1) as f32).round() as usize
}

pub fn slide(ctx: &mut Ctx, slider: Slider, position: f32, stage: Stage) {
    let percent = step(position, usize::from(FULL_VOLUME) + 1) as u8;
    let value = f32::from(percent) / f32::from(FULL_VOLUME);
    let mut volumes = ctx.state.sound.volumes;
    let volume = match slider {
        Slider::ImageMemory => return ctx.state.options.display.image_memory = IMAGE_MEMORY[step(position, IMAGE_MEMORY.len())],
        Slider::General => return ctx.state.options.audio.volume = percent,
        Slider::Interface => &mut volumes.generic,
        Slider::Furni => &mut volumes.furni,
        Slider::Trax => &mut volumes.trax,
        Slider::Wired => &mut volumes.samples,
    };
    *volume = value;
    ctx.emit(Event::Sound(match stage {
        Stage::Moving => SoundRequest::PreviewVolumes(volumes),
        Stage::Settled => SoundRequest::SetVolumes(volumes),
    }));
}

pub fn reset(ctx: &mut Ctx, page: Page) {
    match page {
        Page::Graphics => ctx.state.options.display = Display::default(),
        Page::Sound => {
            ctx.state.options.audio = Audio::default();
            ctx.emit(Event::Sound(SoundRequest::SetVolumes(FULL_VOLUMES)));
        }
        Page::Chat => {
            set_chat(ctx, ChatPreferences::default());
            let defaults = Translation::for_hotel(ctx.state.net.hotel.as_deref());
            ctx.state.translation.apply(defaults);
        }
        Page::Controls => {
            ctx.state.options.shortcuts = Shortcuts::default();
            set_keyboard_layout(ctx, 0);
        }
        Page::Room => {
            disable_camera_follow(ctx, false);
            ctx.state.options.click_through_avatars = false;
            set_ui_flag(ctx, UiFlag::WiredWarningIgnored, false);
        }
        Page::Privacy => {
            ignore_invites(ctx, false);
            set_online_notice(ctx, OnlineIndicator::default());
        }
        Page::Account => {}
        Page::Updates => {
            let updates = &mut ctx.state.options.updates;
            *updates = Updates { looked_ms: updates.looked_ms, ..Updates::default() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_snap_to_the_nearest_step() {
        assert_eq!(IMAGE_MEMORY[step(0.0, IMAGE_MEMORY.len())], 64);
        assert_eq!(IMAGE_MEMORY[step(0.44, IMAGE_MEMORY.len())], 256);
        assert_eq!(IMAGE_MEMORY[step(3.0, IMAGE_MEMORY.len())], 1024);
        assert_eq!(step(0.704, 101), 70);
    }
}
