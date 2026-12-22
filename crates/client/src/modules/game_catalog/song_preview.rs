use proto::messages::{GetOfficialSongId, OfficialSongId};

use super::Catalog;
use crate::content::localization::fill;
use crate::host::{Ctx, Event};
use crate::modules::game_sound::{SongPriority, SongRequest, SoundRequest, song_info};

const LENGTH_TEXT: &str = "catalog.song.length";
const NO_SONG: i32 = -1;
const OFFICIAL_SONG: i32 = 0;
const MS_PER_SECOND: i32 = 1000;
const SECONDS_PER_MINUTE: i32 = 60;
const PREVIEW_START: f64 = 15.0;
const PREVIEW_LENGTH: f64 = 40.0;
const FADE_IN: f64 = 0.5;
const FADE_OUT: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Shown {
    #[default]
    Current,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongPreview {
    song_id: i32,
    official: Option<String>,
    unanswered: bool,
    shown: Shown,
    playing: bool,
}

impl Default for SongPreview {
    fn default() -> Self {
        Self { song_id: NO_SONG, official: None, unanswered: false, shown: Shown::Current, playing: false }
    }
}

fn leading_number(text: &str) -> i32 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let sign = text.len() - digits.len();
    let end = digits.bytes().position(|byte| !byte.is_ascii_digit()).unwrap_or(digits.len());
    text[..sign + end].parse().unwrap_or(OFFICIAL_SONG)
}

fn length_text(template: &str, length_ms: i32) -> String {
    let seconds = length_ms.div_euclid(MS_PER_SECOND);
    let minutes = fill(template, "min", &(seconds / SECONDS_PER_MINUTE).to_string());
    fill(&minutes, "sec", &format!("{:02}", seconds % SECONDS_PER_MINUTE))
}

impl SongPreview {
    pub fn pick(&mut self, extra: &str) {
        self.shown = Shown::Stale;
        if extra.is_empty() {
            self.song_id = NO_SONG;
            return;
        }
        self.song_id = leading_number(extra);
        if self.song_id == OFFICIAL_SONG {
            self.official = Some(extra.to_string());
            self.unanswered = true;
        }
    }

    pub fn official(&mut self, answer: &OfficialSongId) {
        if self.official.as_deref().unwrap_or_default() == answer.code {
            self.song_id = answer.song_id;
            self.shown = Shown::Stale;
        }
    }

    pub fn received(&mut self, song_id: i32) {
        if self.song_id == song_id {
            self.shown = Shown::Stale;
        }
    }

    pub fn stop(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.playing) {
            ctx.emit(Event::Sound(SoundRequest::StopSong(SongPriority::PurchasePreview)));
        }
    }

    pub fn play(&mut self, ctx: &mut Ctx) {
        for priority in [SongPriority::RoomPlaylist, SongPriority::PurchasePreview] {
            ctx.emit(Event::Sound(SoundRequest::ForceNoFadeout(priority)));
        }
        self.playing = true;
        ctx.emit(Event::Sound(SoundRequest::PlaySong(SongRequest {
            song_id: self.song_id,
            priority: SongPriority::PurchasePreview,
            start: PREVIEW_START,
            play_length: PREVIEW_LENGTH,
            fade_in: FADE_IN,
            fade_out: FADE_OUT,
        })));
    }
}

impl Catalog {
    pub(super) fn observe_song(&mut self, ctx: &mut Ctx) {
        let Some(songs) = self.songs.as_mut() else { return };
        if !self.visible {
            songs.stop(ctx);
        }
        if std::mem::take(&mut songs.shown) == Shown::Current {
            return;
        }
        if std::mem::take(&mut songs.unanswered)
            && let Some(code) = songs.official.clone()
        {
            ctx.post(&GetOfficialSongId { code });
        }
        let length = song_info(ctx, songs.song_id).map(|song| song.length).filter(|length| *length >= 0);
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        let template = boot.gamedata.texts.get(LENGTH_TEXT).unwrap_or_default();
        view.show_song(length.map(|length| length_text(&template, length)));
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_names_its_song_by_number_or_by_code() {
        let mut preview = SongPreview::default();
        preview.pick("9004");
        assert_eq!((preview.song_id, preview.unanswered), (9004, false));
        preview.pick("demo_tune");
        assert_eq!((preview.song_id, preview.unanswered), (OFFICIAL_SONG, true));
        preview.official(&OfficialSongId { code: "other".into(), song_id: 3 });
        assert_eq!(preview.song_id, OFFICIAL_SONG);
        preview.official(&OfficialSongId { code: "demo_tune".into(), song_id: 7 });
        assert_eq!((preview.song_id, preview.shown), (7, Shown::Stale));
        preview.pick("");
        assert_eq!(preview.song_id, NO_SONG);
    }

    #[test]
    fn numbers_parse_like_parse_int() {
        assert_eq!((leading_number(" 12abc"), leading_number("-4"), leading_number("x9"), leading_number("")), (12, -4, 0, 0));
    }

    #[test]
    fn lengths_show_minutes_and_padded_seconds() {
        assert_eq!(length_text("Length %min%:%sec%", 65_900), "Length 1:05");
        assert_eq!(length_text("Length %min%:%sec%", 15_960), "Length 0:15");
    }
}
