use proto::messages::{GuideOnDutyStatus, GuideQueues, GuideTicket};
use ui::layout::Node;
use ui::skin::State as Look;

use crate::content::localization::fill;
use crate::host::State;
use crate::modules::game_help::panel::{Panel, friendly};
use crate::widgets::input;

pub const INPUT: &str = "input_widget";
const DUTY: &str = "guide_tool_duty";
const QUEUES: &str = "handle_selection_container";
const REVIEWS: &str = "handle_guardian_tickets";
const REVIEWS_HEIGHT: i32 = 17;
const COUNTS: &str = "online_counts_container";
const WAITING_THRESHOLD: f64 = 3.0;
const DESCRIPTION: &str = "request_description";
const DESCRIPTION_MARGIN: i32 = 10;
const TOUR_ROOM: i32 = 40;

pub fn text(state: &State, key: &str) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_default()
}

pub fn text_with(state: &State, key: &str, params: &[(&str, &str)]) -> String {
    params.iter().fold(text(state, key), |filled, (name, value)| fill(&filled, name, value))
}

pub fn integer(state: &State, key: &str, default: i32) -> i32 {
    state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(key)).and_then(|value| value.trim().parse().ok()).unwrap_or(default)
}

pub fn request_type(state: &State, ticket: GuideTicket) -> String {
    let shown = if ticket == GuideTicket::UserTour { GuideTicket::NewUserTour } else { ticket };
    text(state, &format!("guide.help.request.type.{}", shown.wire()))
}

pub fn show_duty(state: &State, panel: &mut Panel, on_duty: bool) {
    let caption = text(state, if on_duty { "guide.help.guide.tool.duty.on" } else { "guide.help.guide.tool.duty.off" });
    if let Some(duty) = panel.window.node_mut(DUTY) {
        duty.set_caption(&caption);
        duty.state = if on_duty { Look::Selected } else { Look::Default };
    }
    panel.show("disabled_screen", on_duty);
}

pub fn show_queues(panel: &mut Panel, queues: GuideQueues) {
    for (name, on) in [("handle_guide_tickets", queues.tours), ("handle_helper_tickets", queues.help), (REVIEWS, queues.reviews)] {
        panel.window.select(name, on);
    }
}

fn drop_reviews(container: &mut Node) {
    if container.take(REVIEWS).is_none() {
        return;
    }
    if let Some(separator) = container.find_mut("selection_separator") {
        separator.rect.y -= REVIEWS_HEIGHT;
    }
    container.rect.h -= REVIEWS_HEIGHT;
}

pub fn fill_tool(state: &mut State, panel: &mut Panel, status: GuideOnDutyStatus, may_review: bool) {
    if let Some(container) = panel.window.node_mut(QUEUES).filter(|_| !may_review) {
        drop_reviews(container);
    }
    let counts = [("guidesonduty", status.guides), ("helpersonduty", status.helpers), ("guardiansonduty", status.guardians)];
    if let Some(container) = panel.window.node_mut(COUNTS) {
        for (label, (name, _)) in container.children.iter_mut().filter(|node| &*node.kind == "formatted_text").zip(counts) {
            label.name = name.into();
        }
    }
    for (name, amount) in counts {
        let html = text_with(state, &format!("guide.help.guide.tool.{name}"), &[("amount", &amount.to_string())]);
        panel.html(state, name, &html);
    }
}

pub fn fill_pending(state: &State, panel: &mut Panel, ticket: GuideTicket, description: &str, seconds: i32, now: f64) {
    panel.caption("request_type", request_type(state, ticket));
    panel.caption(DESCRIPTION, description);
    let waiting = friendly(state, f64::from(seconds), "", WAITING_THRESHOLD);
    panel.caption("waiting_time", text_with(state, "guide.help.request.user.pending.info.waiting", &[("waitingtime", &waiting)]));
    panel.stamp(state, "request_timestamp", 0.0, now);
}

fn unwrap_description(root: &mut Node, title: String, description: &str) {
    if let Some(greeting) = root.find_mut("frank_greeting") {
        greeting.visible = true;
    }
    let mut left = 0;
    if let Some(heading) = root.find_mut("request_title") {
        heading.caption = title;
        left = heading.rect.x;
    }
    root.take("request_type");
    let Some(list) = root.find_mut("itemlist") else { return };
    let Some(at) = list.children.iter().position(|node| &*node.name == "request_description_wrapper") else { return };
    let mut wrapper = list.children.remove(at);
    if let Some(mut label) = wrapper.take(DESCRIPTION) {
        label.rect.x = left;
        label.margins[1] = DESCRIPTION_MARGIN;
        description.clone_into(&mut label.caption);
        list.children.insert(at, label);
    }
}

pub fn fill_offer(state: &mut State, panel: &mut Panel, ticket: GuideTicket, description: &str) {
    if !ticket.is_tour() {
        panel.caption("request_type", request_type(state, ticket));
        panel.caption(DESCRIPTION, description);
        return;
    }
    let title = text(state, "guide.help.request.guide.accept.tour_request.title");
    let before = panel.window.root.find("itemlist").map_or(0, |list| list.rect.h);
    unwrap_description(&mut panel.window.root, title, description);
    panel.resettle();
    panel.settle(state);
    let grown = panel.window.root.find("skip_link").map_or(0, |link| link.rect.y + link.rect.h) - before;
    if let Some(border) = panel.window.node_mut("border") {
        border.rect.h += grown;
    }
    let (width, height) = (panel.window.root.rect.w, panel.window.root.rect.h);
    panel.window.root.resize(width, height + grown + TOUR_ROOM);
}

pub fn fill_input(state: &State, panel: &mut Panel, key: &str, name: &str) {
    let empty = text_with(state, key, &[("name", name)]);
    let limit = integer(state, "guide.help.request.max.chat.message.length", 150);
    if let Some(widget) = panel.window.node_mut(INPUT) {
        input::set_empty_message(widget, empty);
        input::limit(widget, limit);
    }
    panel.resettle();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::skin::Rect;

    fn node(name: &str, rect: Rect, children: Vec<Node>) -> Node {
        Node { name: name.into(), rect, children, ..Node::default() }
    }

    #[test]
    fn the_review_queue_disappears_without_its_permission() {
        let line = node("selection_separator", Rect::new(0, 94, 229, 2), Vec::new());
        let mut container = node(QUEUES, Rect::new(0, 70, 227, 97), vec![node(REVIEWS, Rect::default(), Vec::new()), line]);
        drop_reviews(&mut container);
        drop_reviews(&mut container);
        assert_eq!((container.rect.h, container.children.len(), container.children[0].rect.y), (80, 1, 77));
    }

    #[test]
    fn tour_requests_show_their_description_without_scrolling() {
        let label = node(DESCRIPTION, Rect::new(0, 0, 195, 16), Vec::new());
        let wrapper = node("request_description_wrapper", Rect::new(70, 63, 205, 80), vec![label]);
        let title = node("request_title", Rect::new(70, 0, 170, 47), Vec::new());
        let list = node("itemlist", Rect::new(0, 0, 280, 221), vec![title, node("request_type", Rect::default(), Vec::new()), wrapper]);
        let mut root = node("", Rect::default(), vec![list]);
        unwrap_description(&mut root, "Tour".into(), "show me");
        let list = root.find("itemlist").unwrap();
        assert_eq!(list.children.len(), 2);
        let label = &list.children[1];
        assert_eq!((label.rect.x, label.margins[1], label.caption.as_str()), (70, 10, "show me"));
    }
}
