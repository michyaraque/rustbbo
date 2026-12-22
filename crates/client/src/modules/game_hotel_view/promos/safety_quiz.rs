use ui::layout::Node;

use crate::imaging::likeness::Cut;
use crate::modules::game_hotel_view::kit::{Action, Kit};
use crate::modules::game_hotel_view::live::Live;
use crate::modules::game_hotel_view::portraits::{SOUTH, Seat, Who, head};

const BUTTON: &str = "safety_quiz_button";
const PORTRAIT: &str = "avatar";

pub struct SafetyQuiz {
    node: Node,
    seats: [Seat; 1],
}

impl SafetyQuiz {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut node = kit.widget("safety_quiz_promo")?;
        let slot: Box<str> = format!("{}_portrait", node.name).into();
        if let Some(canvas) = node.find_mut(PORTRAIT) {
            canvas.name.clone_from(&slot);
        }
        if let Some(button) = node.find_mut(BUTTON) {
            button.name = kit.actions.register(Action::SafetyBooklet);
        }
        Some(Self { node: kit.autosize(node), seats: [Seat::new(slot, Who::Me, head(SOUTH), Cut::Whole)] })
    }
}

impl Live for SafetyQuiz {
    fn node(&self) -> &Node {
        &self.node
    }

    fn seats(&mut self) -> &mut [Seat] {
        &mut self.seats
    }
}
