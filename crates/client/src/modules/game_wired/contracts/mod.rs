mod element;
mod icons;
mod items;
mod layout;
mod rules;
#[cfg(test)]
mod tests;
mod window;

pub use self::rules::RuleEditor;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{ChestItemType, WiredContract, WiredContractUpdateResult};
use proto::wire::Reader;
use render::Quad;

use self::element::{ElementWindow, Target};
use self::icons::ItemIcons;
use self::rules::Keys;
use self::window::{ContractKind, ContractWindow, RuleRequest};
use super::ERROR_TITLE;
use super::form::{Caption, Control, ControlId, Form};
use super::form_window::{FormEvent, FormWindow, Start};
use super::hit::Hit;
use crate::host::{Boot, Client, Ctx, Event, Frame, State};

const NAME: &str = "game_wired_contracts";

#[derive(Default)]
pub struct WiredContracts {
    requested: Option<i32>,
    windows: Vec<ContractWindow>,
    element: Option<ElementWindow>,
    keys: Keys,
    icons: ItemIcons,
    place: Option<(i32, i32)>,
}

impl ModuleDef<Client> for WiredContracts {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .describe("Wired contract windows")
        .deps(&["game_wired"])
        .autoload(48)
        .layer(151)
        .packets(&["WiredOpenContract", "WiredContractContents", "WiredContractUpdateResult"]);
}

fn alert(ctx: &mut Ctx, problem: &Caption) {
    let boot = ctx.state.boot.clone();
    let message = problem.localized(&|key: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(key)));
    super::alert(ctx, format!("${{{ERROR_TITLE}}}"), message);
}

fn rule_icons(form: &Form) -> impl Iterator<Item = (String, &ChestItemType)> {
    form.controls.iter().enumerate().flat_map(|(id, control)| {
        let nodes = match control {
            Control::Rule(rule) => rule.nodes.as_slice(),
            _ => &[],
        };
        nodes.iter().enumerate().filter_map(move |(i, n)| n.node.item_type.as_ref().map(|item| (Hit::item_icon(ControlId(id), i), item)))
    })
}

fn draw(window: &mut FormWindow, icons: &[(String, Vec<Quad>)], ctx: &mut Ctx, frame: &mut Frame) {
    let slots: Vec<(&str, &[Quad])> = icons.iter().map(|(name, quads)| (name.as_str(), quads.as_slice())).collect();
    window.draw_with(ctx, frame, &slots);
}

impl WiredContracts {
    fn shown(&mut self) -> Option<&mut ContractWindow> {
        self.windows.iter_mut().find(|w| w.window.visible())
    }

    fn hide_element(&mut self, ctx: &mut Ctx) {
        if let Some(element) = self.element.as_mut().filter(|e| e.window.visible()) {
            element.hide(ctx);
        }
    }

    fn hide_all(&mut self, ctx: &mut Ctx) {
        self.hide_element(ctx);
        if let Some(place) = self.shown().and_then(|w| w.hide(ctx)) {
            self.place = Some(place);
        }
    }

    fn show(&mut self, ctx: &mut Ctx, contract: &WiredContract) {
        self.hide_all(ctx);
        let Some(kind) = ContractKind::of(contract) else { return };
        let at = self.windows.iter().position(|w| w.kind == kind).unwrap_or_else(|| {
            self.windows.push(ContractWindow::new(kind));
            self.windows.len() - 1
        });
        let shown = &mut self.windows[at];
        shown.load(&mut self.keys, contract, ctx.state.wired_write());
        shown.window.set_start(self.place.map_or(Start::Centre { dx: 0 }, Start::At));
        shown.window.show();
    }

    fn edit_element(&mut self, ctx: &mut Ctx, request: &RuleRequest) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (target, node) = match request {
            RuleRequest::Add(rule) => (Target::Rule(*rule), None),
            RuleRequest::Edit(key, node) => (Target::Node(*key), Some(node)),
        };
        let table = &boot.content.ui.table.root;
        let element = self.element.get_or_insert_with(ElementWindow::new);
        element.open(&boot.gamedata, table, target, node, ctx.state.wired_write());
    }

    fn save_element(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(element) = self.element.as_ref() else { return };
        match element.save(&boot.gamedata) {
            Err(problem) => alert(ctx, &problem),
            Ok(saved) => {
                if let Some((target, node)) = saved
                    && let Some(contract) = self.windows.iter_mut().find(|w| w.window.visible())
                {
                    match target {
                        Target::Rule(rule) => contract.add_node(&mut self.keys, rule, node),
                        Target::Node(key) => contract.update_node(key, node),
                    }
                }
                self.hide_element(ctx);
            }
        }
    }

    fn click_element(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(element) = self.element.as_mut() else { return };
        match element.window.click(ctx, x, y) {
            Some(FormEvent::Closed) => self.hide_element(ctx),
            Some(FormEvent::Saved) => self.save_element(ctx),
            Some(FormEvent::Changed(_)) => element.sync(),
            Some(FormEvent::Pressed(_)) | None => {}
        }
    }

    fn click_contract(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(contract) = self.windows.iter_mut().find(|w| w.window.visible()) else { return };
        match contract.window.click(ctx, x, y) {
            Some(FormEvent::Closed) => self.hide_all(ctx),
            Some(FormEvent::Saved) => ctx.post(&contract.contract()),
            Some(FormEvent::Changed(_)) => contract.sync(),
            Some(FormEvent::Pressed(control)) => {
                if let Some(request) = contract.pressed(&mut self.keys, control) {
                    self.edit_element(ctx, &request);
                }
            }
            None => {}
        }
    }

    fn icons<'a>(
        &mut self,
        items: impl Iterator<Item = (String, &'a ChestItemType)>,
        boot: &Boot,
        state: &mut State,
    ) -> Vec<(String, Vec<Quad>)> {
        items.map(|(slot, item)| (slot, self.icons.icon(item, &boot.gamedata, &mut state.assets))).collect()
    }

    fn forms(&mut self) -> impl Iterator<Item = &mut FormWindow> {
        let element = self.element.as_mut().map(|e| &mut e.window);
        self.windows.iter_mut().map(|w| &mut w.window).chain(element).filter(|w| w.visible())
    }
}

impl Module<Client> for WiredContracts {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "WiredOpenContract" => {
                let Ok(id) = r.int() else { return };
                self.requested = Some(id);
                ctx.send("WiredOpenContract", |w| {
                    w.int(id);
                });
            }
            "WiredContractContents" => {
                let Ok(contract) = WiredContract::parse(r) else { return };
                if self.requested == Some(contract.id) {
                    self.requested = None;
                    self.show(ctx, &contract);
                }
            }
            "WiredContractUpdateResult" => {
                let Ok(result) = WiredContractUpdateResult::parse(r) else { return };
                if result.success {
                    self.hide_all(ctx);
                } else {
                    alert(ctx, &Caption::key(format!("wiredcontracts.error.{}", result.fail_code)));
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        for form in self.forms() {
            form.update(ctx);
        }
        let can_write = ctx.state.wired_write();
        if let Some(element) = self.element.as_mut().filter(|e| e.window.visible()) {
            element.searched(can_write);
            element.end_inspection(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                self.requested = None;
                self.hide_all(ctx);
                self.place = None;
                self.element = None;
            }
            Event::Submit { focus } if focus.owner == NAME => self.forms().for_each(|form| form.submit(ctx, focus)),
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(element) = self.element.as_mut().filter(|e| e.window.visible()) {
                    element.press(ctx, x, y);
                }
                if let Some(contract) = self.shown() {
                    contract.window.press(ctx, x, y);
                }
            }
            &Event::DoubleClick { x, y } => {
                if let Some(element) = self.element.as_mut().filter(|e| e.window.visible()) {
                    element.double_click(ctx, x as i32, y as i32);
                }
            }
            Event::Release { .. } => self.forms().for_each(FormWindow::release),
            &Event::Hover { x, y } => self.forms().for_each(|form| form.hover(x as i32, y as i32)),
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                self.click_contract(ctx, x, y);
                self.click_element(ctx, x, y);
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(at) = self.windows.iter().position(|w| w.window.visible()) {
            let mut contract = self.windows.swap_remove(at);
            let icons = self.icons(rule_icons(&contract.window.form), &boot, ctx.state);
            draw(&mut contract.window, &icons, ctx, frame);
            self.windows.push(contract);
        }
        if let Some(mut element) = self.element.take() {
            if element.window.visible() {
                element.render_table(ctx);
                let item = element.selected().map(|item| (Hit::item_icon(element.icon, 0), item));
                let icons = self.icons(item.into_iter(), &boot, ctx.state);
                draw(&mut element.window, &icons, ctx, frame);
            }
            self.element = Some(element);
        }
    }
}
