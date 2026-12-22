use assets::gamedata::Variables;
use assets::products::Products;
use proto::messages::{NewUserGift, NewUserGiftChoice, NewUserGiftStep, NewUserProduct};
use ui::layout::Node;

use crate::host::{Boot, Ctx, Event, Frame};
use crate::windows::view_panel::{Layer, Panel};

const VIEW: &str = "nux_gift_selection";
const LIST: &str = "nux_gift_selection_list";
const HEADING: &str = "option_heading";
const BUTTON: &str = "option_button";
const PICTURE: &str = "option_bitmap";
const CLOSE: &str = "header_button_close";
const GIFT_PREFIX: &str = "gift_";
const IMAGE_LIBRARY: &str = "${image.library.url}";
const TITLE: &str = "nux.gift.selection.title";
const SEPARATOR: &str = "nux.gift.selection.separator";
const DEFAULT_SEPARATOR: &str = ", ";
const ENCODED_SPACE: &str = "%20";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Continues,
    Complete,
}

struct Selection {
    steps: Vec<NewUserGiftStep>,
    choices: Vec<NewUserGiftChoice>,
}

impl Selection {
    fn current(&self) -> Option<&NewUserGiftStep> {
        self.steps.get(self.choices.len())
    }

    fn choose(&mut self, gift: usize) -> Option<Progress> {
        let step = self.current()?;
        let choice = NewUserGiftChoice { day: step.day, step: step.step, gift: i32::try_from(gift).ok()? };
        self.choices.push(choice);
        Some(if self.current().is_some() { Progress::Continues } else { Progress::Complete })
    }
}

pub struct Gifts {
    panel: Option<Panel>,
    selection: Selection,
}

struct Names<'a> {
    texts: &'a Variables,
    products: &'a Products,
}

impl Names<'_> {
    fn product(&self, product: &NewUserProduct) -> String {
        if let Some(key) = &product.text_key {
            return self.texts.get(key).unwrap_or_else(|| key.clone());
        }
        if let Some(name) = self.products.name(&product.code).filter(|name| !name.is_empty()) {
            return name.to_owned();
        }
        let key = format!("product_{}_name", product.code);
        self.texts.get(&key).unwrap_or(key)
    }

    fn gift(&self, gift: &NewUserGift) -> String {
        let separator = self.texts.get(SEPARATOR).map_or_else(|| DEFAULT_SEPARATOR.to_owned(), |text| text.replace(ENCODED_SPACE, " "));
        gift.products.iter().map(|product| self.product(product)).collect::<Vec<_>>().join(&separator)
    }
}

fn option(template: &Node, index: usize, gift: &NewUserGift, names: &Names) -> Node {
    let mut option = template.clone();
    if let Some(heading) = option.find_mut(HEADING) {
        heading.caption = names.gift(gift);
    }
    if let (Some(picture), Some(thumbnail)) = (option.find_mut(PICTURE), &gift.thumbnail) {
        picture.vars.insert("asset_uri".into(), format!("{IMAGE_LIBRARY}{thumbnail}").into());
    }
    if let Some(button) = option.find_mut(BUTTON) {
        button.name = format!("{GIFT_PREFIX}{index}").into();
    }
    option
}

fn picked(path: &[String]) -> Option<usize> {
    path.iter().find_map(|name| name.strip_prefix(GIFT_PREFIX)?.parse().ok())
}

impl Gifts {
    pub fn open(ctx: &mut Ctx, steps: Vec<NewUserGiftStep>) -> Self {
        let mut gifts = Self { panel: None, selection: Selection { steps, choices: Vec::new() } };
        gifts.show(ctx);
        gifts
    }

    fn show(&mut self, ctx: &mut Ctx) {
        self.panel = Panel::open(ctx, VIEW, Layer::Window).map(Panel::centred);
        let (Some(panel), Some(boot)) = (self.panel.as_mut(), ctx.state.boot.as_ref()) else { return };
        panel.show(CLOSE, false);
        fill(panel, &self.selection, boot);
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Vec<NewUserGiftChoice>> {
        let path = self.panel.as_mut()?.clicked(&ctx.state.ui, event)?;
        match self.selection.choose(picked(&path)?)? {
            Progress::Continues => self.show(ctx),
            Progress::Complete => return Some(std::mem::take(&mut self.selection.choices)),
        }
        None
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(panel) = self.panel.as_mut() {
            panel.draw(ctx, frame, &[]);
        }
    }
}

fn fill(panel: &mut Panel, selection: &Selection, boot: &Boot) {
    let Some(step) = selection.current() else { return };
    let names = Names { texts: &boot.gamedata.texts, products: &boot.content.products };
    if let Some(list) = panel.window.node_mut(LIST)
        && let Some(template) = list.children.first().cloned()
    {
        list.children = step.gifts.iter().enumerate().map(|(index, gift)| option(&template, index, gift, &names)).collect();
    }
    let total = selection.steps.len();
    if total > 1 {
        let title = boot.gamedata.texts.get(TITLE).unwrap_or_default();
        panel.title(&format!("{title} {}/{total}", selection.choices.len() + 1));
    }
    panel.resettle();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(code: &str, key: Option<&str>) -> NewUserProduct {
        NewUserProduct { code: code.into(), text_key: key.map(str::to_owned) }
    }

    #[test]
    fn a_gift_is_named_after_its_text_its_product_or_its_code() {
        let texts = Variables::parse("nux.gift.selection.separator=%20+%20\nnux.gift.lamp=A lamp\nproduct_sofa_name=A sofa");
        let products = Products::parse(br#"{"productdata":{"product":[{"code":"desk","name":"A desk"}]}}"#).unwrap();
        let names = Names { texts: &texts, products: &products };
        let gift = NewUserGift {
            thumbnail: None,
            products: vec![product("x", Some("nux.gift.lamp")), product("desk", None), product("sofa", None), product("rug", None)],
        };
        assert_eq!(names.gift(&gift), "A lamp + A desk + A sofa + product_rug_name");
        assert_eq!(names.product(&product("x", Some("nux.gift.none"))), "nux.gift.none");
    }

    #[test]
    fn every_step_takes_one_choice() {
        let step = |step| NewUserGiftStep { day: 2, step, gifts: vec![NewUserGift::default(); 2] };
        let mut selection = Selection { steps: vec![step(1), step(4)], choices: Vec::new() };
        assert_eq!(selection.choose(1), Some(Progress::Continues));
        assert_eq!(selection.choose(0), Some(Progress::Complete));
        assert_eq!(selection.choose(0), None);
        let expected = [NewUserGiftChoice { day: 2, step: 1, gift: 1 }, NewUserGiftChoice { day: 2, step: 4, gift: 0 }];
        assert_eq!(selection.choices, expected);
    }

    #[test]
    fn a_button_names_its_gift() {
        let path = |name: &str| vec!["frame".to_owned(), name.to_owned()];
        assert_eq!([picked(&path("gift_2")), picked(&path("option_button"))], [Some(2), None]);
    }
}
