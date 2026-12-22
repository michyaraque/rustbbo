use super::Inventory;
use super::model::Group;
use crate::host::Ctx;
use crate::modules::game_sound::{SongCard, song_info};

fn label(group: &mut Group, song: &SongCard) {
    group.name.clone_from(&song.name);
    group.description.clone_from(&song.creator);
}

impl Inventory {
    pub(super) fn name_songs(&mut self, ctx: &mut Ctx) {
        if !std::mem::take(&mut self.unnamed_songs) {
            return;
        }
        for group in self.groups.iter_mut().filter(|group| group.is_song()) {
            if let Some(song) = song_info(ctx, group.peek().extra) {
                label(group, &song);
            }
        }
    }

    pub(super) fn song_received(&mut self, ctx: &Ctx, song_id: i32) {
        let Some(song) = ctx.state.sound.songs.get(&song_id) else { return };
        for group in self.groups.iter_mut().filter(|group| group.is_song() && group.peek().extra == song_id) {
            label(group, song);
        }
    }
}
