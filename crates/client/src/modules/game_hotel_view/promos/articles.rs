use proto::messages::{ArticleLink, PromoArticle};
use ui::layout::Node;

use crate::modules::game_hotel_view::kit::{Action, Kit, accommodate, caption, colorize, image, set_image, show};
use crate::modules::game_hotel_view::live::{Live, Outbox, Reply, Request, named};

const REFRESH_PERIOD: f64 = 600.0;
const FADE: f64 = 0.5;
const BUTTON: &str = "button";
const PICTURE: &str = "promo_image";
const FADED: [&str; 4] = ["promo_title", "promo_text", BUTTON, PICTURE];
const NAVIGATION: &str = "navigation";
const DISK_ON: &str = "progress_disk_flat_on";
const DISK_OFF: &str = "progress_disk_flat_off";

#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    since: f64,
    turned: bool,
}

pub struct Articles {
    node: Node,
    template: Node,
    disks: Vec<Box<str>>,
    articles: Vec<PromoArticle>,
    current: usize,
    shown: usize,
    pointed: Option<usize>,
    asked: Option<f64>,
    fade: Option<Fade>,
    picture: Option<(i32, i32)>,
    stale: bool,
    redraw: bool,
}

fn picture_uri(article: &PromoArticle) -> String {
    format!("${{image.library.url}}{}", article.image)
}

fn has_button(link: &ArticleLink) -> bool {
    match link {
        ArticleLink::Web(url) => !url.is_empty(),
        ArticleLink::Client(_) => true,
        ArticleLink::None => false,
    }
}

fn opacity(elapsed: f64) -> f32 {
    if elapsed < FADE { (1.0 - elapsed / FADE) as f32 } else { ((elapsed - FADE) / FADE).min(1.0) as f32 }
}

fn blend(node: &mut Node, opacity: f32) {
    for name in FADED {
        if let Some(part) = node.find_mut(name) {
            part.blend = opacity;
        }
    }
}

impl Articles {
    pub fn build(kit: &mut Kit) -> Option<Self> {
        let mut template = kit.widget("promo_article")?;
        colorize(&mut template, &kit.config.common);
        let root = template.name.clone();
        let mut disks = Vec::new();
        if let Some(navigation) = template.find_mut(NAVIGATION) {
            for (index, disk) in navigation.children.iter_mut().enumerate() {
                disk.name = format!("{root}_article_{index}").into();
                disks.push(disk.name.clone());
            }
        }
        Some(Self {
            node: kit.autosize(template.clone()),
            template,
            disks,
            articles: Vec::new(),
            current: 0,
            shown: 0,
            pointed: None,
            asked: None,
            fade: None,
            picture: None,
            stale: false,
            redraw: false,
        })
    }

    fn go_to(&mut self, index: usize, now: f64) {
        if self.articles.is_empty() {
            return;
        }
        let same = index == self.current;
        self.current = if index < self.articles.len() { index } else { 0 };
        if same {
            self.turn();
        } else {
            self.fade = Some(Fade { since: now, turned: false });
        }
    }

    fn turn(&mut self) {
        self.shown = self.current;
        self.picture = None;
        self.stale = true;
    }

    fn write(&mut self, kit: &mut Kit) {
        let Some(article) = self.articles.get(self.shown) else { return };
        let mut node = self.template.clone();
        caption(&mut node, "promo_title", article.title.clone());
        caption(&mut node, "promo_text", article.body.clone());
        caption(&mut node, BUTTON, article.button.clone());
        show(&mut node, BUTTON, has_button(&article.link));
        show(&mut node, PICTURE, !article.image.is_empty());
        image(&mut node, PICTURE, picture_uri(article));
        if let (Some((width, height)), Some(picture)) = (self.picture, node.find_mut(PICTURE)) {
            let widest = picture.width_limits.1;
            picture.rect.w = if widest > 0 { width.min(widest) } else { width };
            picture.rect.h = height;
        }
        let mut node = kit.autosize(node);
        accommodate(&mut node);
        self.node = node;
        self.light_disks();
    }

    fn light_disks(&mut self) {
        for (index, name) in self.disks.iter().enumerate() {
            let Some(region) = self.node.find_mut(name) else { continue };
            region.visible = index < self.articles.len();
            let lit = index == self.current || self.pointed == Some(index);
            if let Some(disk) = region.children.first_mut() {
                set_image(disk, if lit { DISK_ON } else { DISK_OFF });
            }
        }
    }

    fn fit_picture(&mut self, kit: &Kit) {
        if self.picture.is_none()
            && let Some(article) = self.articles.get(self.shown).filter(|article| !article.image.is_empty())
        {
            self.picture = kit.image_size(&picture_uri(article));
            self.stale |= self.picture.is_some();
        }
    }

    fn advance(&mut self, now: f64) -> Option<f32> {
        let fade = self.fade.as_mut()?;
        let elapsed = now - fade.since;
        if elapsed >= FADE && !std::mem::replace(&mut fade.turned, true) {
            self.turn();
        }
        if elapsed >= FADE * 2.0 {
            self.fade = None;
        }
        Some(opacity(elapsed))
    }
}

impl Live for Articles {
    fn node(&self) -> &Node {
        &self.node
    }

    fn refresh(&mut self, out: &mut Outbox) {
        if self.asked.is_none_or(|asked| asked + REFRESH_PERIOD < out.now) {
            self.asked = Some(out.now);
            out.push(Request::Articles);
        } else {
            self.go_to(self.current, out.now);
        }
    }

    fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        if let Reply::Articles(articles) = reply {
            self.articles.clone_from(articles);
            self.refresh(out);
        }
    }

    fn prepare(&mut self, kit: &mut Kit, _: &mut Outbox) -> bool {
        let opacity = self.advance(kit.now);
        self.fit_picture(kit);
        let mut changed = std::mem::take(&mut self.stale);
        if changed {
            self.write(kit);
        }
        if std::mem::take(&mut self.redraw) {
            self.light_disks();
            changed = true;
        }
        if let Some(opacity) = opacity {
            blend(&mut self.node, opacity);
            changed = true;
        }
        changed
    }

    fn click(&mut self, path: &[String], out: &mut Outbox) {
        if named(path, BUTTON) {
            match self.articles.get(self.current).map(|article| &article.link) {
                Some(ArticleLink::Web(url)) => out.perform(Action::WebPage(url.clone())),
                Some(ArticleLink::Client(link)) => out.perform(Action::ClientLink(link.clone())),
                Some(ArticleLink::None) | None => {}
            }
        } else if let Some(index) = self.disks.iter().position(|disk| named(path, disk)) {
            self.go_to(index, out.now);
        }
    }

    fn hover(&mut self, path: &[String]) {
        let pointed = self.disks.iter().position(|disk| named(path, disk));
        self.redraw |= pointed != self.pointed;
        self.pointed = pointed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_article_fades_out_and_back_in() {
        assert_eq!([0.0, 0.25, 0.5, 0.75, 1.0, 2.0].map(opacity), [1.0, 0.5, 0.0, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn a_web_link_without_an_address_has_no_button() {
        assert!(has_button(&ArticleLink::Web("https://news.example".into())));
        assert!(!has_button(&ArticleLink::Web(String::new())));
        assert!(has_button(&ArticleLink::Client(String::new())));
        assert!(!has_button(&ArticleLink::None));
    }
}
