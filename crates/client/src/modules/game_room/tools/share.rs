use assets::gamedata::{Gamedata, Variables};
use ui::layout::Node;
use ui::window::Window;

use crate::localization::fill;

const EMBED_SRC: &str = "navigator.embed.src";
const EMBED_DIRECT: &str = "embed_src_direct_txt";
const DIRECT_TEMPLATE: &str = "${url.prefix}/room/%roomId%";
const URL_PREFIX: &str = "url.prefix";
const USER_HASH: &str = "user.hash";
const PRIVATE: &str = "private";
const AMAZON_THUMBNAILS: &str = "new.navigator.official.room.thumbnails.in.amazon";
const THUMBNAIL_BASE: &str = "navigator.thumbnail.url_base";
const IMAGE_LIBRARY: &str = "image.library.url";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnteredRoom {
    pub flat_id: i32,
    pub official_pic: Option<String>,
}

pub fn embed_data(texts: &Variables, variables: &Variables, room: Option<&EnteredRoom>, key: &str, template: &str) -> String {
    let (room_type, room_id) = room.map_or((String::new(), String::new()), |r| (PRIVATE.to_string(), r.flat_id.to_string()));
    let variable = |name: &str| variables.get(name).unwrap_or_default();
    match texts.get(key) {
        Some(text) => {
            let text = fill(&variables.expand(&text), "roomType", &room_type);
            let text = fill(&text, "embedCode", &variable(USER_HASH));
            fill(&text, "roomId", &room_id)
        }
        None if !template.is_empty() => template.replacen("${url.prefix}", &variable(URL_PREFIX), 1).replacen("%roomId%", &room_id, 1),
        None => template.to_string(),
    }
}

pub fn thumbnail_url(variables: &Variables, room: &EnteredRoom) -> String {
    let variable = |name: &str| variables.get(name).unwrap_or_default();
    match &room.official_pic {
        Some(_) if variable(AMAZON_THUMBNAILS) == "true" => format!("{}{}.png", variable(THUMBNAIL_BASE), room.flat_id),
        Some(pic) => format!("{}{pic}", variable(IMAGE_LIBRARY)),
        None => format!("{}{}.png", variable(THUMBNAIL_BASE), room.flat_id),
    }
}

pub struct ShareWindow {
    pub window: Window,
    pub drag: Option<(i32, i32)>,
}

impl ShareWindow {
    pub fn new(template: &Node, gamedata: &Gamedata, room: Option<&EnteredRoom>, screen: (i32, i32)) -> Self {
        let mut window = Window::new(template.clone());
        let (texts, variables) = (&gamedata.texts, &gamedata.variables);
        window.caption("embed_src_txt", embed_data(texts, variables, room, EMBED_SRC, ""));
        window.caption(EMBED_DIRECT, embed_data(texts, variables, room, EMBED_DIRECT, DIRECT_TEMPLATE));
        if let (Some(room), Some(image)) = (room, window.node_mut("thumbnail_image")) {
            image.vars.insert("asset_uri".into(), thumbnail_url(variables, room).into());
        }
        window.arrange();
        let b = window.root.rect;
        window.origin = ((screen.0 - b.w) / 2 - b.x, (screen.1 - b.h) / 2 - b.y);
        Self { window, drag: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_data_fills_the_localization_or_the_template() {
        let room = EnteredRoom { flat_id: 42, official_pic: None };
        let texts = Variables::parse("navigator.embed.src=<a href=\"${url.prefix}/%roomType%/%roomId%?%embedCode%\">");
        let variables = Variables::parse("url.prefix=https://example.test\nuser.hash=abc");
        assert_eq!(embed_data(&texts, &variables, Some(&room), EMBED_SRC, ""), "<a href=\"https://example.test/private/42?abc\">");
        assert_eq!(embed_data(&texts, &variables, Some(&room), EMBED_DIRECT, DIRECT_TEMPLATE), "https://example.test/room/42");
        assert_eq!(embed_data(&texts, &variables, None, EMBED_DIRECT, DIRECT_TEMPLATE), "https://example.test/room/");
        assert_eq!(embed_data(&Variables::default(), &variables, Some(&room), EMBED_SRC, ""), "");
    }

    #[test]
    fn thumbnails_follow_the_official_picture_rules() {
        let v = Variables::parse("navigator.thumbnail.url_base=https://thumbs.test/\nimage.library.url=https://images.test/");
        let private = EnteredRoom { flat_id: 5, official_pic: None };
        let official = EnteredRoom { flat_id: 6, official_pic: Some("officialrooms/pic.png".into()) };
        assert_eq!(thumbnail_url(&v, &private), "https://thumbs.test/5.png");
        assert_eq!(thumbnail_url(&v, &official), "https://images.test/officialrooms/pic.png");
        let amazon =
            Variables::parse("navigator.thumbnail.url_base=https://thumbs.test/\nnew.navigator.official.room.thumbnails.in.amazon=true");
        assert_eq!(thumbnail_url(&amazon, &official), "https://thumbs.test/6.png");
    }
}
