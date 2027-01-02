use plugins::api::{ChatHost, CommandInfo, PastLine};
use plugins::bubbles::{Bubble, Speaker, Voice};
use plugins::color::Color;
use plugins::limits::LONGEST_SPEECH;
use proto::messages::Chat;
use ui::edit::Selection;

use super::{Desk, Wish, short};
use crate::chat::available::own_styles;
use crate::host::Event;
use crate::modules::client_plugins::bubbles::{bubble, style};
use crate::modules::client_plugins::changes::ChatChange;
use crate::modules::client_plugins::reach;
use crate::modules::game_avatar::own_unit;
use crate::modules::game_chat::bubble::ChatKind;
use crate::modules::game_chat::commands::KNOWN;
use crate::modules::game_chat::history::EntryKind;
use crate::modules::game_chat::{self, Cleared, Speech};

const LONGEST_LINE: usize = 300;
const LONGEST_NOTICE: usize = 1_000;

fn voice(kind: ChatKind) -> Option<Voice> {
    match kind {
        ChatKind::Speak => Some(Voice::Say),
        ChatKind::Shout => Some(Voice::Shout),
        ChatKind::Whisper => Some(Voice::Whisper),
        ChatKind::Notification => None,
    }
}

impl Desk<'_, '_> {
    pub fn tell(&mut self, text: &str, bubble: Bubble) {
        let Some(index) = own_unit(self.ctx.state) else { return };
        let text = short(text, LONGEST_NOTICE);
        self.record_output(&text);
        self.ctx.emit(Event::LocalChat(Chat { index, text, style: style(bubble), ..Chat::default() }));
    }

    fn may_write(&self, line: &str) -> bool {
        let said = game_chat::split(self.ctx, line, false).text;
        let is_admitted = [line, &said].into_iter().all(|line| self.kept.commands.admit(line, &self.kept.reach));
        if !is_admitted {
            log::warn!("plugin {} does not have the permission of the command it writes", self.package.about.id);
        }
        is_admitted
    }

    pub(super) fn speak(&mut self, kind: game_chat::Voice, text: &str, bubble: Option<Bubble>) {
        if !self.may_write(text) {
            return;
        }
        let style = bubble.map(style).filter(|style| own_styles(self.ctx.state).contains(style));
        self.ctx.emit(Event::Speak(Speech { kind, text: short(text, LONGEST_SPEECH), style }));
    }

    fn change_chat(&mut self, change: ChatChange) {
        self.wishes.push(Wish::Chat(change));
    }
}

impl ChatHost for Desk<'_, '_> {
    fn say(&mut self, text: &str) {
        self.speak(game_chat::Voice::Speak, text, None);
    }

    fn shout(&mut self, text: &str) {
        self.speak(game_chat::Voice::Shout, text, None);
    }

    fn whisper(&mut self, name: &str, text: &str) {
        self.speak(game_chat::Voice::Whisper(name.to_owned()), text, None);
    }

    fn say_with(&mut self, voice: Voice, text: &str, bubble: Bubble) {
        let kind = if voice == Voice::Shout { game_chat::Voice::Shout } else { game_chat::Voice::Speak };
        self.speak(kind, text, Some(bubble));
    }

    fn whisper_with(&mut self, name: &str, text: &str, bubble: Bubble) {
        self.speak(game_chat::Voice::Whisper(name.to_owned()), text, Some(bubble));
    }

    fn notice(&mut self, text: &str) {
        self.tell(&self.phrases.say(text), Bubble::Notice);
    }

    fn notice_with(&mut self, text: &str, bubble: Bubble) {
        self.tell(&self.phrases.say(text), bubble);
    }

    fn bubble(&mut self) -> Bubble {
        let chat = &self.ctx.state.chat_style;
        bubble(chat.lent.or(chat.chosen).unwrap_or(chat.preferred))
    }

    fn my_bubbles(&mut self) -> Vec<Bubble> {
        let own = own_styles(self.ctx.state);
        Bubble::ALL.iter().copied().filter(|&bubble| own.contains(&style(bubble))).collect()
    }

    fn choose_bubble(&mut self, bubble: Bubble) {
        let style = style(bubble);
        if own_styles(self.ctx.state).contains(&style) {
            self.kept.loans.speak_with(self.ctx, style);
        }
    }

    fn written(&mut self) -> String {
        self.ctx.state.input.clone()
    }

    fn write(&mut self, text: &str) {
        if reach::begins_the_own_command(&self.ctx.state.input) {
            return;
        }
        let text = short(text, LONGEST_SPEECH);
        self.ctx.state.input_selection = Selection::at(text.chars().count());
        self.ctx.state.input = text;
    }

    fn color_written(&mut self, color: Option<Color>) {
        self.change_chat(ChatChange::Ink(color));
    }

    fn color_box(&mut self, color: Option<Color>) {
        self.change_chat(ChatChange::Paper(color));
    }

    fn resize(&mut self, percent: u32) {
        self.change_chat(ChatChange::Size(percent));
    }

    fn hide_bubbles_of(&mut self, speaker: Speaker) {
        self.change_chat(ChatChange::Quiet { speaker, is_quiet: true });
    }

    fn show_bubbles_of(&mut self, speaker: Speaker) {
        self.change_chat(ChatChange::Quiet { speaker, is_quiet: false });
    }

    fn hide_bubbles_of_user(&mut self, name: &str) {
        self.change_chat(ChatChange::QuietUser { name: name.to_owned(), is_quiet: true });
    }

    fn show_bubbles_of_user(&mut self, name: &str) {
        self.change_chat(ChatChange::QuietUser { name: name.to_owned(), is_quiet: false });
    }

    fn blocked_seconds(&mut self) -> Option<u32> {
        self.ctx.state.chat_block.remaining().map(|seconds| u32::try_from(seconds).unwrap_or_default())
    }

    fn history(&mut self) -> Vec<PastLine> {
        let lines = self.ctx.state.chat_history.entries().filter_map(|entry| match &entry.kind {
            EntryKind::Chat(line) => Some(PastLine {
                name: line.name.clone(),
                text: line.text.clone(),
                voice: voice(line.kind),
                bubble: bubble(line.style),
                time: entry.stamp.clone(),
            }),
            EntryKind::RoomChange { .. } => None,
        });
        lines.collect()
    }

    fn clear_screen(&mut self) {
        self.ctx.emit(Event::ClearChat(Cleared::Screen));
    }

    fn clear_history(&mut self) {
        self.ctx.emit(Event::ClearChat(Cleared::History));
    }

    fn commands(&mut self) -> Vec<CommandInfo> {
        let known = KNOWN.iter().map(|command| CommandInfo {
            name: command.name.to_owned(),
            description: command.description.to_owned(),
            plugin: None,
        });
        let added = self.ctx.state.added_commands.iter().map(|command| CommandInfo {
            name: command.name.clone(),
            description: command.description.clone(),
            plugin: Some(command.owner.clone()),
        });
        known.chain(added).collect()
    }

    fn run(&mut self, line: &str) {
        if self.may_write(line) {
            self.ctx.emit(Event::Text { line: short(line, LONGEST_LINE), shift: false });
        } else if self.ctx.state.input.is_empty() {
            self.write(line);
        }
    }
}
