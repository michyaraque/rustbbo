use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use render::Quad;
use ui::window::Window;

use crate::host::State;
use crate::imaging::image_box;
use crate::imaging::portrait::Faces;
use crate::modules::game_furni::actions;
use crate::modules::game_furni::dialog::Dialog;

pub const PORTRAITS: [&str; 2] = ["avatar_left", "avatar_right"];
const NAMES: [&str; 2] = ["name_left", "name_right"];
const DATE: &str = "date";
const PORTRAIT_SIZE: (i32, i32) = (70, 115);
const DIRECTIONS: [u8; 2] = [2, 4];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Inscription<'a> {
    names: [&'a str; 2],
    figures: [&'a str; 2],
    date: &'a str,
}

impl<'a> Inscription<'a> {
    fn read(values: &'a [String]) -> Self {
        let value = |index: usize| values.get(index).map(String::as_str).unwrap_or_default();
        Self { names: [value(1), value(2)], figures: [value(3), value(4)], date: value(5) }
    }
}

fn view(logic: &str) -> Option<&'static str> {
    match logic {
        "furniture_lovelock" => Some("lovelock_engraving"),
        "furniture_wildwest_wanted" => Some("wildwest_engraving"),
        "furniture_hween_lovelock" => Some("halloween_engraving"),
        _ => None,
    }
}

#[derive(Default)]
struct Portrait {
    figure: Vec<FigureEntry>,
    direction: u8,
    quads: Vec<Quad>,
    drawn: Option<u64>,
}

pub struct Engraving {
    pub dialog: Dialog,
    composer: Composer,
    portraits: [Portrait; 2],
}

impl Engraving {
    pub fn open(state: &mut State, furni_id: i32) -> Option<Self> {
        let view = view(actions::logic_of(state, furni_id)?)?;
        let mut window = Window::new(state.instantiate(view)?);
        let inscription = Inscription::read(state.furni.floor.get(&furni_id)?.object.data.values.strings());
        for (node, name) in NAMES.into_iter().zip(inscription.names) {
            window.caption(node, name);
        }
        window.caption(DATE, inscription.date);
        let [left, right] = inscription.figures.map(parse_figure);
        let portrait = |figure, direction| Portrait { figure, direction, ..Portrait::default() };
        let portraits = [portrait(left, DIRECTIONS[0]), portrait(right, DIRECTIONS[1])];
        Some(Self { dialog: Dialog::centered(window, state), composer: Composer::default(), portraits })
    }

    pub fn paint(&mut self, state: &mut State) {
        let epoch = state.assets.epoch();
        let Some(boot) = state.boot.as_ref() else { return };
        for portrait in self.portraits.iter_mut().filter(|portrait| portrait.drawn != Some(epoch) && !portrait.figure.is_empty()) {
            let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
            let complete = faces.standing(&mut self.composer, &portrait.figure, portrait.direction, &mut portrait.quads);
            image_box::centre(&mut portrait.quads, PORTRAIT_SIZE);
            portrait.drawn = complete.then_some(epoch);
        }
    }

    pub fn parts(&mut self) -> (&mut Window, [(&'static str, &[Quad]); 2]) {
        let [left, right] = &self.portraits;
        (&mut self.dialog.window, [(PORTRAITS[0], &left.quads), (PORTRAITS[1], &right.quads)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inscriptions_follow_the_state_of_the_furni() {
        let values = ["1", "Alma", "Bruno", "hd-180-1", "hd-600-2", "12-22-2026"].map(String::from);
        let read = Inscription::read(&values);
        assert_eq!((read.names, read.figures, read.date), (["Alma", "Bruno"], ["hd-180-1", "hd-600-2"], "12-22-2026"));
        assert_eq!(Inscription::read(&values[..1]).names, ["", ""]);
    }

    #[test]
    fn every_friend_furni_has_its_own_card() {
        assert_eq!(view("furniture_hween_lovelock"), Some("halloween_engraving"));
        assert_eq!(view("furniture_multistate"), None);
    }
}
