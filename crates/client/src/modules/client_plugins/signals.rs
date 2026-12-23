use plugins::events::{Event as Heard, EventKind, Notification as Told, SoundPlay};

use super::Plugins;
use super::desk::sounds;
use super::people;
use super::translate::notices::kind;
use crate::host::Ctx;
use crate::modules::game_sound::SoundRequest;
use crate::session::notification::Notification;

impl Plugins {
    /// Whether somebody wants to hear of an event that is not the work of a plugin.
    fn is_told(&mut self, kind: EventKind) -> bool {
        if let Some(at) = self.untold.iter().position(|untold| *untold == kind) {
            self.untold.swap_remove(at);
            return false;
        }
        self.hears(kind)
    }

    pub(super) fn friend_moved(&mut self, ctx: &mut Ctx, id: i32, is_online: bool) {
        let kind = if is_online { EventKind::FriendOnline } else { EventKind::FriendOffline };
        if !self.hears(kind) {
            return;
        }
        let Some(friend) = ctx.state.friends.get(&id).map(people::friend) else { return };
        self.happened.push(if is_online { Heard::FriendOnline(friend) } else { Heard::FriendOffline(friend) });
    }

    pub(super) fn song_started(&mut self, ctx: &mut Ctx, id: i32) {
        if self.hears(EventKind::SongStarted)
            && let Some(song) = sounds::song(&ctx.state.sound, id)
        {
            self.happened.push(song.into());
        }
    }

    pub(super) fn admits_notification(&mut self, ctx: &mut Ctx, notification: &mut Notification) -> bool {
        if !self.is_told(EventKind::Notification) {
            return true;
        }
        let told = Told::new(kind(notification.style), notification.text.clone());
        let heard = self.tell(ctx, told.into());
        let is_admitted = !heard.is_cancelled();
        if let Heard::Notification(told) = heard {
            notification.text = told.text;
        }
        is_admitted
    }

    pub(super) fn admits_sound(&mut self, ctx: &mut Ctx, request: &mut SoundRequest) -> bool {
        let (SoundRequest::Play(cue) | SoundRequest::Loop(cue, _)) = request else { return true };
        if !self.is_told(EventKind::Sound) {
            return true;
        }
        let sound = sounds::sound(*cue);
        let heard = self.tell(ctx, SoundPlay::new(sound).into());
        let is_admitted = !heard.is_cancelled();
        if let Heard::Sound(play) = heard
            && let Some(changed) = sounds::cue(play.sound)
        {
            *cue = changed;
        }
        is_admitted
    }
}
