use proto::messages::BotSkill;
use ui::layout::Node;
use ui::window::Window;

pub const FIGURE_STRING: i32 = 1;
pub const CHATTER_MARKOV: i32 = 2;
pub const RANDOM_WALK: i32 = 3;
pub const DANCE: i32 = 4;
pub const CHANGE_NAME: i32 = 5;
pub const INCLIENT_LINK: i32 = 7;
pub const NUX_PROCEED: i32 = 8;
pub const NUX_TAKE_TOUR: i32 = 10;
pub const NO_PICK_UP: i32 = 12;
pub const NAVIGATOR_SEARCH: i32 = 14;
pub const DONATE_FURNITURE_TO_USER: i32 = 24;
pub const DONATE_FURNITURE_TO_ALL: i32 = 25;

const LINK_PREFIX: &str = ":link ";
const NUX_PREFIX: &str = "nux_proceed_";
const LINK_TEMPLATE: &str = "link_template";
const FIRST_PROCEED: &str = "nux_proceed_1";
const TOUR_LINK: &str = "help/tour";
const SEARCH_LINK: &str = "navigator/search/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewer {
    pub room_owner: bool,
    pub any_room_controller: bool,
    pub wired_inspect: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Pick,
    Command { skill: i32, data: String },
    Configure(i32),
    Tour,
    Link(String),
    WiredInspect,
}

pub fn buttons(skills: &[i32], viewer: Viewer) -> Vec<&'static str> {
    let has = |s: i32| skills.contains(&s);
    let mut shown = Vec::new();
    if (skills.is_empty() || !has(NO_PICK_UP)) && (viewer.room_owner || viewer.any_room_controller) {
        shown.push("pick");
    }
    let mut show = |name: &'static str, visible: bool| {
        if visible {
            shown.push(name);
        }
    };
    if !skills.is_empty() {
        show("donate_to_all", has(DONATE_FURNITURE_TO_ALL));
        show("donate_to_user", has(DONATE_FURNITURE_TO_USER));
        if viewer.room_owner {
            show("change_bot_name", has(CHANGE_NAME));
            show("dress_up", has(FIGURE_STRING));
            show("random_walk", has(RANDOM_WALK));
            show("setup_chat", has(CHATTER_MARKOV));
            show("dance", has(DANCE));
        }
        show("nux_take_tour", has(NUX_TAKE_TOUR));
    }
    show("wired_inspect", viewer.wired_inspect);
    shown
}

fn labelled(template: &Node, name: String, label: &str) -> Node {
    let mut node = template.clone();
    node.name = name.into();
    node.visible = true;
    if let Some(text) = node.find_mut("label") {
        text.caption = label.into();
    }
    node
}

pub fn add_skill_buttons(window: &mut Window, commands: &[BotSkill]) {
    let Some(list) = window.node_mut("buttons") else { return };
    let template = list.children.iter().find(|c| &*c.name == LINK_TEMPLATE).cloned();
    let proceed = list.children.iter().find(|c| &*c.name == FIRST_PROCEED).cloned();
    for skill in commands {
        let parts: Vec<&str> = skill.data.split(',').collect();
        match skill.id {
            INCLIENT_LINK | NAVIGATOR_SEARCH if parts.len() == 2 => {
                let Some(template) = &template else { continue };
                let target = if skill.id == INCLIENT_LINK { parts[1].to_string() } else { format!("{SEARCH_LINK}{}", parts[1]) };
                list.children.push(labelled(template, format!("{LINK_PREFIX}{target}"), parts[0]));
            }
            NUX_PROCEED if skill.data.is_empty() => {
                if let Some(n) = list.children.iter_mut().find(|c| &*c.name == FIRST_PROCEED) {
                    n.visible = true;
                }
            }
            NUX_PROCEED if parts.len() == 2 => {
                let step: i32 = parts[1].trim().parse().unwrap_or(0);
                let Some(at) = list.children.iter().position(|c| &*c.name == FIRST_PROCEED) else { continue };
                if step == 1 {
                    let first = &mut list.children[at];
                    first.visible = true;
                    if let Some(text) = first.find_mut("label") {
                        text.caption = parts[0].into();
                    }
                } else if let Some(proceed) = &proceed {
                    let index = (at as i32 + step - 1).clamp(0, list.children.len() as i32) as usize;
                    list.children.insert(index, labelled(proceed, format!("{NUX_PREFIX}{step}"), parts[0]));
                }
            }
            _ => {}
        }
    }
}

pub fn action(button: &str) -> Option<Action> {
    let command = |skill: i32| Some(Action::Command { skill, data: String::new() });
    match button {
        "pick" => Some(Action::Pick),
        "setup_chat" => Some(Action::Configure(CHATTER_MARKOV)),
        "change_bot_name" => Some(Action::Configure(CHANGE_NAME)),
        "random_walk" => command(RANDOM_WALK),
        "dress_up" => command(FIGURE_STRING),
        "dance" => command(DANCE),
        "donate_to_all" => command(DONATE_FURNITURE_TO_ALL),
        "donate_to_user" => command(DONATE_FURNITURE_TO_USER),
        "nux_take_tour" => Some(Action::Tour),
        "wired_inspect" => Some(Action::WiredInspect),
        other => match (other.strip_prefix(LINK_PREFIX), other.strip_prefix(NUX_PREFIX)) {
            (Some(link), _) => Some(Action::Link(link.to_string())),
            (None, Some(step)) => Some(Action::Command { skill: NUX_PROCEED, data: step.to_string() }),
            (None, None) => None,
        },
    }
}

pub fn tour_link() -> &'static str {
    TOUR_LINK
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: Viewer = Viewer { room_owner: true, any_room_controller: false, wired_inspect: false };
    const GUEST: Viewer = Viewer { room_owner: false, any_room_controller: false, wired_inspect: false };

    #[test]
    fn owners_see_the_skills_of_the_bot() {
        assert_eq!(buttons(&[], OWNER), vec!["pick"]);
        assert_eq!(buttons(&[NO_PICK_UP], OWNER), Vec::<&str>::new());
        assert_eq!(buttons(&[DANCE, RANDOM_WALK, NUX_TAKE_TOUR], OWNER), vec!["pick", "random_walk", "dance", "nux_take_tour"]);
        assert_eq!(buttons(&[DANCE, DONATE_FURNITURE_TO_ALL], GUEST), vec!["donate_to_all"]);
        let inspector = Viewer { wired_inspect: true, ..GUEST };
        assert_eq!(buttons(&[], inspector), vec!["wired_inspect"]);
    }

    #[test]
    fn buttons_map_to_bot_commands() {
        assert_eq!(action("dance"), Some(Action::Command { skill: DANCE, data: String::new() }));
        assert_eq!(action("nux_proceed_3"), Some(Action::Command { skill: NUX_PROCEED, data: "3".into() }));
        assert_eq!(action(":link navigator/search/demo"), Some(Action::Link("navigator/search/demo".into())));
        assert_eq!(action("setup_chat"), Some(Action::Configure(CHATTER_MARKOV)));
        assert_eq!(action("unknown"), None);
    }
}
