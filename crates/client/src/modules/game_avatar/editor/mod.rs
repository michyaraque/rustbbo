mod category;
pub mod clothes;
mod model;
mod effects;
use crate::imaging::figure_container as figure;
mod images;
mod parts;
mod view;
mod wardrobe;
mod views;

use avatar::figure::SetGender;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    FigureSetIds, GetHotLooks, GetSelectedNftWardrobeOutfit, GetUserNftWardrobe, GetWardrobe, NftWardrobeSelection, SaveUserNftWardrobe,
    SaveWardrobeOutfit, SetClothingChangeData, UnitKind, UpdateFigureData, Wardrobe, parse_hot_looks, parse_nft_wardrobe,
};
use proto::wire::Reader;
use render::Quad;

use self::category::ItemKind;
use self::model::{Config, Editor, GridContent, Request, Session};
use self::images::{GET_MORE_ICON, Images, Paint, REMOVE_ICON, Size, Source};
use self::parts::{PartsTab, TAB_BOY, TAB_GIRL, Tab};
use self::view::{
    COLOR_PREFIXES, EditorView, Hovered, LOOK_BITMAP_PREFIX, LOOK_PREFIX, NFT_BITMAP_PREFIX, NFT_PREFIX, PART_BITMAP_PREFIX, PART_PREFIX,
    PREVIEW, SLOT_IMAGE_PREFIX, SLOT_PREFIX,
};
use self::wardrobe::{Membership, collection_name_key};
use crate::host::{Boot, Client, Ctx, Event, Frame};
use crate::windows::WindowPainter;

const NAME: &str = "game_avatar_editor";
const HOT_LOOKS: i8 = 20;
const WHEEL_STEP: i32 = 20;
const THUMB: Size = Size { w: 50, h: 50 };
const OUTFIT: Size = Size { w: 35, h: 60 };
const SLOT: Size = Size { w: 22, h: 48 };
const PREVIEW_SIZE: Size = Size { w: 125, h: 210 };
const LINK_ID: &str = "avatareditor";
const LINK_OPEN: &str = "open";
const DIMMED: &str = "avatareditor.show.clubitems.dimmed";
const CLUB_FIRST: &str = "avatareditor.show.clubitems.first";
const SELLABLE: &str = "avatareditor.support.sellablefurni";
const SLOTS: &str = "avatareditor.wardrobe.slots";
const DEFAULT_SLOTS: i32 = 10;
const CLOTHES_PAGE: &str = "catalog.clothes.page";
const EFFECTS_TAB: &str = "effects.in.avatar.editor";
const MISC_TAB: &str = "clothing.misc.tab.enabled";
const EFFECTS_PAGE: &str = "avatareditor.effects.buy.button.catalog.page.name";
const EFFECT_PACKETS: [&str; 5] = ["AvatarEffectAdded", "AvatarEffectActivated", "AvatarEffectExpired", "AvatarEffectSelected", "AvatarEffect"];

#[derive(Default)]
pub struct AvatarEditor {
    editor: Option<Editor>,
    view: Option<EditorView>,
    images: Images,
    owned_sets: Vec<i32>,
    sources: Vec<(String, Source, Size)>,
    drag: Option<(i32, i32)>,
    placed: bool,
    purpose: Purpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Purpose {
    #[default]
    OwnLook,
    FurniClothes(i32),
}

impl ModuleDef<Client> for AvatarEditor {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Avatar editor and wardrobe (clothes window)")
        .autoload(41)
        .layer(108)
        .packets(&[
            "UserRights",
            "Wardrobe",
            "HotLooks",
            "FigureSetIds",
            "UserNftWardrobe",
            "UserNftWardrobeSelection",
            "AvatarEffectAdded",
            "AvatarEffectActivated",
            "AvatarEffectExpired",
            "AvatarEffectSelected",
            "AvatarEffect",
        ]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Click {
    Close,
    Save,
    Rotate,
    ToggleWardrobe,
    Tab(Tab),
    Gender(figure::Gender),
    SubTab(String),
    Part(usize),
    Color(usize, usize),
    Store(i32),
    Wear(i32),
    HotLook(usize),
    Nft(usize),
    GetMoreEffects,
}

fn index_after(name: &str, prefix: &str) -> Option<usize> {
    name.strip_prefix(prefix)?.parse().ok()
}

fn classify(path: &[String]) -> Option<Click> {
    let in_tabs = path.iter().any(|n| n == "mainTabs");
    let slot = path.iter().find_map(|n| n.strip_prefix(SLOT_PREFIX).and_then(|i| i.parse::<i32>().ok()));
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" => Some(Click::Close),
        "save" => Some(Click::Save),
        "rotate_avatar" => Some(Click::Rotate),
        "wardrobe" => Some(Click::ToggleWardrobe),
        "get_more_button" => Some(Click::GetMoreEffects),
        TAB_BOY => Some(Click::Gender(figure::Gender::Male)),
        TAB_GIRL => Some(Click::Gender(figure::Gender::Female)),
        "set_button" => slot.map(Click::Store),
        "get_button" | "get_figure" => slot.map(Click::Wear),
        n if in_tabs => Tab::from_name(n).map(Click::Tab),
        n if n.starts_with("tab_") => Some(Click::SubTab(n.to_string())),
        n => index_after(n, PART_PREFIX)
            .map(Click::Part)
            .or_else(|| index_after(n, COLOR_PREFIXES[0]).map(|i| Click::Color(0, i)))
            .or_else(|| index_after(n, COLOR_PREFIXES[1]).map(|i| Click::Color(1, i)))
            .or_else(|| index_after(n, LOOK_PREFIX).map(Click::HotLook))
            .or_else(|| index_after(n, NFT_PREFIX).map(Click::Nft)),
    })
}

fn variable(boot: &Boot, key: &str) -> Option<String> {
    boot.gamedata.variables.get(key)
}

fn flag(boot: &Boot, key: &str) -> bool {
    variable(boot, key).is_some_and(|v| matches!(v.to_lowercase().as_str(), "1" | "true"))
}

fn config(boot: &Boot) -> Config {
    Config {
        dimmed: flag(boot, DIMMED),
        club_items_first: flag(boot, CLUB_FIRST),
        sellable_support: flag(boot, SELLABLE),
        wardrobe_slots: variable(boot, SLOTS).and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_SLOTS),
        clothes_page: variable(boot, CLOTHES_PAGE).filter(|p| !p.is_empty()),
    }
}

impl AvatarEditor {
    fn session<'a>(ctx: &Ctx, boot: &'a Boot, owned: &'a [i32]) -> Session<'a> {
        let (club_level, membership) = ctx
            .state
            .me
            .as_ref()
            .map_or((0, Membership::default()), |m| (m.club_level, Membership { club: m.has_club(), vip: m.has_vip() }));
        Session { data: &boot.content.avatar.figure, club_level, membership, owned_sets: owned }
    }

    fn become_editor_of(&mut self, purpose: Purpose) {
        if std::mem::replace(&mut self.purpose, purpose) != purpose {
            self.editor = None;
            self.view = None;
        }
    }

    fn open_clothes(&mut self, ctx: &mut Ctx, furni: &clothes::FurniClothes) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let name = ctx.state.me.as_ref().map(|me| me.name.clone()).unwrap_or_default();
        self.become_editor_of(Purpose::FurniClothes(furni.id));
        if self.editor.is_none() {
            self.editor = Some(Editor::new(config(&boot)));
            let hidden: Vec<Tab> = Tab::ALL.into_iter().filter(|tab| !clothes::TABS.contains(tab)).collect();
            self.view = EditorView::new(&boot.content.ui.avatar_editor, &name, &hidden);
            self.placed = false;
        }
        let session = Self::session(ctx, &boot, &self.owned_sets);
        if let Some(editor) = self.editor.as_mut() {
            editor.open_clothes(&session, &furni.figure, furni.gender.code());
        }
        if let Some(view) = self.view.as_mut() {
            view.window.root.set_caption(&boot.gamedata.texts.get(clothes::TITLE).unwrap_or_default());
            view.window.visible = true;
        }
    }

    fn open(&mut self, ctx: &mut Ctx) {
        self.become_editor_of(Purpose::OwnLook);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some((figure, gender, name)) = ctx.state.me.as_ref().map(|m| (m.figure.clone(), m.gender.clone(), m.name.clone())) else {
            return;
        };
        if self.editor.is_none() {
            ctx.post(&GetHotLooks(HOT_LOOKS));
            ctx.post(&GetUserNftWardrobe);
            ctx.post(&GetSelectedNftWardrobeOutfit);
            self.editor = Some(Editor::new(config(&boot)));
            let hidden: Vec<Tab> = [(Tab::Effects, EFFECTS_TAB), (Tab::Misc, MISC_TAB)]
                .into_iter()
                .filter(|(_, key)| !flag(&boot, key))
                .map(|(tab, _)| tab)
                .collect();
            self.view = EditorView::new(&boot.content.ui.avatar_editor, &name, &hidden);
            self.placed = false;
        }
        let session = Self::session(ctx, &boot, &self.owned_sets);
        if let Some(editor) = self.editor.as_mut() {
            editor.effects.sync(&ctx.state.avatar_effects, ctx.time());
            editor.open(&session, &figure, &gender);
        }
        if let Some(view) = self.view.as_mut() {
            view.window.visible = true;
        }
    }

    fn open_effects(&mut self, ctx: &mut Ctx) {
        self.open(ctx);
        let Some(boot) = ctx.state.boot.clone().filter(|boot| flag(boot, EFFECTS_TAB)) else { return };
        let session = Self::session(ctx, &boot, &self.owned_sets);
        if let Some(editor) = self.editor.as_mut() {
            editor.select_tab(&session, Tab::Effects);
        }
    }

    fn flush(&mut self, ctx: &mut Ctx) {
        let Some(editor) = self.editor.as_mut() else { return };
        for request in std::mem::take(&mut editor.requests) {
            match request {
                Request::UpdateFigure { figure, gender } if let Purpose::FurniClothes(furni_id) = self.purpose => {
                    ctx.post(&SetClothingChangeData { furni_id, gender: gender.code().to_string(), figure });
                }
                Request::UpdateFigure { figure, gender } => ctx.post(&UpdateFigureData { figure, gender: gender.code().to_string() }),
                Request::SaveNft(id) => ctx.post(&SaveUserNftWardrobe(id)),
                Request::GetSelectedNft => ctx.post(&GetSelectedNftWardrobeOutfit),
                Request::GetWardrobe => ctx.post(&GetWardrobe),
                Request::SaveWardrobe { slot, figure, gender } => {
                    ctx.post(&SaveWardrobeOutfit { slot, figure, gender: gender.code().to_string() })
                }
                Request::ClubCenter => ctx.emit(crate::session::club::open_center()),
                Request::CatalogPage(page) => ctx.emit(Event::OpenCatalogPage(page)),
                Request::SelectEffect(kind) => ctx.emit(Event::SelectAvatarEffect(kind)),
            }
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (Some(view), Some(editor)) = (self.view.as_mut(), self.editor.as_mut()) else { return };
        if !editor.open || !view.window.accepts(&ctx.state.ui, x, y) {
            return;
        }
        let Some(click) = view.window.hit(x, y).and_then(|p| classify(&p)) else { return };
        editor.effects.sync(&ctx.state.avatar_effects, ctx.time());
        let session = Self::session(ctx, &boot, &self.owned_sets);
        match click {
            Click::Close => editor.cancel(&session),
            Click::Save => {
                if editor.save_enabled {
                    editor.save(&session);
                }
            }
            Click::Rotate => editor.rotate(),
            Click::ToggleWardrobe => {
                if !editor.wardrobe_disabled {
                    editor.toggle_wardrobe(&session);
                }
            }
            Click::Tab(tab) => editor.select_tab(&session, tab),
            Click::Gender(gender) => {
                if editor.current == Some(Tab::Generic) {
                    editor.set_gender(&session, gender);
                }
            }
            Click::SubTab(name) => {
                if let Some(tab) = view.parts_tab().filter(|t| *t != PartsTab::Generic) {
                    editor.select_sub_tab(tab, &name);
                }
            }
            Click::Part(index) if editor.current == Some(Tab::Effects) => editor.select_effect(index),
            Click::Part(index) => {
                editor.select_part(index);
            }
            Click::GetMoreEffects => {
                if let Some(page) = variable(&boot, EFFECTS_PAGE) {
                    ctx.emit(Event::OpenCatalogPage(page));
                }
            }
            Click::Color(layer, index) => editor.select_color(layer, index),
            Click::Store(slot) => editor.store_outfit(slot),
            Click::Wear(slot) => editor.wear_outfit(&session, slot),
            Click::HotLook(index) => editor.select_hot_look(&session, index),
            Click::Nft(index) => {
                editor.select_nft(&session, index);
                let text = editor.nfts.selected.and_then(|i| editor.nfts.items.get(i)).map(|item| {
                    let name = collection_name_key(&item.contract_key).and_then(|k| boot.gamedata.texts.get(k)).unwrap_or_default();
                    format!("{name} #{}", item.id)
                });
                if let Some(text) = text {
                    view.set_collectible_text(text);
                }
            }
        }
        if !editor.open {
            view.window.visible = false;
            self.drag = None;
        }
    }

    fn hover(&mut self, x: i32, y: i32) {
        let (Some(view), Some(editor)) = (self.view.as_mut(), self.editor.as_ref()) else { return };
        if !editor.open {
            return;
        }
        if let Some((dx, dy)) = self.drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.window.hover(x, y, false);
        let path = view.window.hit(x, y);
        let sub_tabs = view.parts_tab().map(PartsTab::hover_tabs).unwrap_or_default();
        let hovered = path.as_deref().and_then(|p| {
            p.iter().rev().find_map(|n| {
                if let Some(name) = sub_tabs.iter().find(|t| **t == n.as_str()) {
                    return Some(Hovered::SubTab(name));
                }
                index_after(n, PART_PREFIX)
                    .map(Hovered::Part)
                    .or_else(|| index_after(n, COLOR_PREFIXES[0]).map(|i| Hovered::Color(0, i)))
                    .or_else(|| index_after(n, COLOR_PREFIXES[1]).map(|i| Hovered::Color(1, i)))
            })
        });
        view.hover(hovered, editor);
    }

    fn effect_packet(&mut self, ctx: &Ctx, name: &str, r: &mut Reader) {
        let own = ctx.state.me.as_ref().and_then(|m| {
            ctx.state.units.map.values().find(|u| u.info.web_id == m.id && u.info.kind == UnitKind::User).map(|u| u.info.index)
        });
        let Some(editor) = self.editor.as_mut() else { return };
        editor.effects.sync(&ctx.state.avatar_effects, ctx.time());
        if let Err(e) = effects::packet(editor, own, name, r) {
            log::warn!("{name}: {e}");
        }
    }

    fn rebuild_sources(&mut self) {
        self.sources.clear();
        let Some(editor) = self.editor.as_ref() else { return };
        let figure = editor.figure();
        self.sources.push((
            PREVIEW.to_string(),
            Source::Preview { figure: figure.figure_string(), direction: figure.direction, effect: figure.effect.max(0) as u32 },
            PREVIEW_SIZE,
        ));
        if editor.grid.visible
            && let Some(GridContent::Parts(tab, kind)) = editor.grid.content
            && let Some(data) = editor.parts[tab as usize].category(kind)
        {
            for (i, part) in data.parts.iter().enumerate() {
                let source = match (part.kind, part.set) {
                    (ItemKind::Remove, _) => Source::Icon { asset: REMOVE_ICON, disabled: part.disabled },
                    (ItemKind::GetMore, _) => Source::Icon { asset: GET_MORE_ICON, disabled: part.disabled },
                    (ItemKind::Part, Some(set)) if !part.use_colors => {
                        Source::Face { figure: figure.figure_with_face(set.id as i32), disabled: part.disabled }
                    }
                    (ItemKind::Part, Some(set)) => Source::Part {
                        kind,
                        set: set.id,
                        colors: part.colors.iter().map(|c| c.map(|c| c.rgb)).collect(),
                        use_colors: part.use_colors,
                        disabled: part.disabled,
                    },
                    (ItemKind::Part, None) => continue,
                };
                self.sources.push((format!("{PART_BITMAP_PREFIX}{i}"), source, THUMB));
            }
        }
        match editor.current {
            Some(Tab::HotLooks) => {
                for (i, look) in editor.hot_looks.shown.iter().enumerate() {
                    self.sources.push((format!("{LOOK_BITMAP_PREFIX}{i}"), Source::Look { figure: look.figure.clone(), gender: look.gender.set_gender() }, OUTFIT));
                }
            }
            Some(Tab::Nfts) => {
                for (i, item) in editor.nfts.items.iter().enumerate() {
                    self.sources.push((format!("{NFT_BITMAP_PREFIX}{i}"), Source::Look { figure: item.figure.clone(), gender: SetGender::parse(&item.gender) }, OUTFIT));
                }
            }
            _ => {}
        }
        if editor.side == model::Side::Wardrobe {
            for slot in editor.wardrobe.slots.iter().filter(|s| s.shows_figure()) {
                let figure = slot.figure.clone().unwrap_or_default();
                self.sources.push((format!("{SLOT_IMAGE_PREFIX}{}", slot.id), Source::Slot { figure, gender: slot.gender().set_gender() }, SLOT));
            }
        }
    }
}

impl Module<Client> for AvatarEditor {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        match name {
            "FigureSetIds" => self.owned_sets = FigureSetIds::parse(r).map(|f| f.set_ids).unwrap_or_default(),
            "UserRights" => {
                let Ok(club) = r.int() else { return };
                let session = Self::session(ctx, &boot, &self.owned_sets);
                if let Some(editor) = self.editor.as_mut() {
                    editor.set_rights(&session, club);
                }
            }
            "Wardrobe" => {
                let Ok(wardrobe) = Wardrobe::parse(r) else { return };
                let membership = Self::session(ctx, &boot, &self.owned_sets).membership;
                if let Some(editor) = self.editor.as_mut() {
                    editor.receive_wardrobe(&wardrobe.outfits, membership);
                }
            }
            "HotLooks" => {
                if let (Ok(looks), Some(editor)) = (parse_hot_looks(r), self.editor.as_mut()) {
                    editor.receive_hot_looks(&looks);
                }
            }
            "UserNftWardrobe" => {
                if let (Ok(items), Some(editor)) = (parse_nft_wardrobe(r), self.editor.as_mut()) {
                    editor.receive_nfts(items);
                }
            }
            name if EFFECT_PACKETS.contains(&name) => self.effect_packet(ctx, name, r),
            "UserNftWardrobeSelection" => {
                let Ok(selection) = NftWardrobeSelection::parse(r) else { return };
                let session = Self::session(ctx, &boot, &self.owned_sets);
                if let Some(editor) = self.editor.as_mut() {
                    editor.receive_nft_selection(&session, selection);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::OpenAvatarEditor => self.open(ctx),
            Event::EditFurniClothes(ref clothes) => self.open_clothes(ctx, clothes),
            Event::OpenAvatarEffects => self.open_effects(ctx),
            Event::ClientLink(ref link) if link.split('/').take(2).eq([LINK_ID, LINK_OPEN]) => self.open(ctx),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                let (Some(view), Some(editor)) = (self.view.as_ref(), self.editor.as_ref()) else { return };
                let (x, y) = (x as i32, y as i32);
                if editor.open && view.window.accepts(&ctx.state.ui, x, y) && view.window.drag_handle(x, y) {
                    self.drag = Some((x - view.window.origin.0, y - view.window.origin.1));
                }
            }
            Event::Release { .. } => self.drag = None,
            Event::Hover { x, y } => self.hover(x as i32, y as i32),
            Event::Wheel { steps, x, y } => {
                if let (Some(view), Some(editor)) = (self.view.as_mut(), self.editor.as_ref())
                    && editor.open
                {
                    view.window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            _ => {}
        }
        self.flush(ctx);
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        if let Some(editor) = self.editor.as_mut() {
            editor.tick(dt);
        }
        self.flush(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(editor), Some(view)) = (self.editor.as_mut(), self.view.as_mut()) else { return };
        if !editor.open {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let has_session = ctx.state.me.is_some();
        let rebuild = editor.changed || editor.preview_changed;
        if editor.changed {
            view.sync(editor, has_session);
            crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
            view.window.arrange();
            editor.images.clear();
            editor.changed = false;
        }
        if !self.placed {
            view.window.center(ctx.state.screen.size());
            self.placed = true;
        }
        editor.preview_changed = false;
        if editor.current == Some(Tab::Effects)
            && let Some(params) = view.window.root.find_mut("effectParamsContainer")
        {
            let texts = |key: &str| boot.gamedata.texts.get(key);
            if effects::sync_params(params, &editor.effects.grid, ctx.time(), &texts) {
                crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
                view.window.arrange();
            }
        }
        if rebuild {
            self.rebuild_sources();
        }
        let counter = super::render::frame_counter(ctx.time() * 1000.0);
        let state = &mut *ctx.state;
        let mut paint = Paint {
            avatar: &boot.content.avatar,
            gamedata: &boot.gamedata,
            ui: &boot.content.ui,
            assets: &mut state.assets,
            compositions: &mut state.compositions,
            overlay: &mut frame.overlay,
            counter,
        };
        self.images.begin();
        for (name, source, size) in &self.sources {
            self.images.prepare(&mut paint, name, source, *size);
        }
        self.images.end();
        let bitmaps: Vec<(&str, &[Quad])> = self.sources.iter().map(|(n, _, _)| (n.as_str(), self.images.quads(n))).collect();
        let Some(view) = self.view.as_mut() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut view.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn clicks_resolve_to_editor_actions() {
        assert_eq!(classify(&path(&["", "mainTabs", "", "torso"])), Some(Click::Tab(Tab::Torso)));
        assert_eq!(classify(&path(&["", "contentArea", "head_content", "tab_hat"])), Some(Click::SubTab("tab_hat".into())));
        assert_eq!(classify(&path(&["", "generic_content", TAB_GIRL])), Some(Click::Gender(figure::Gender::Female)));
        assert_eq!(classify(&path(&["", "thumbs", "", "part_12"])), Some(Click::Part(12)));
        assert_eq!(classify(&path(&["", "palette1", "", "colorb_3"])), Some(Click::Color(1, 3)));
        assert_eq!(classify(&path(&["", "slot_4", "get_button"])), Some(Click::Wear(4)));
        assert_eq!(classify(&path(&["", "slot_9", "set_button"])), Some(Click::Store(9)));
        assert_eq!(classify(&path(&["", "hotlooks", "look_2", "button"])), Some(Click::HotLook(2)));
        assert_eq!(classify(&path(&["", "header_button_close"])), Some(Click::Close));
    }
}
