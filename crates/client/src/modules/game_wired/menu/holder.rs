use ahash::AHashMap;
use proto::messages::{
    ENTITY_TYPE_USER, PermanentVariables, VARIABLE_ACTION_CREATE, VARIABLE_ACTION_DELETE, VARIABLE_ACTION_SET_VALUE, WiredVariable,
};
use ui::layout::Node;
use ui::skin::State;
use ui::window::Window;

use super::inspection::{ValueRow, ValueTexts};
use crate::windows::table::{Align, Column, Table, TableEvent};
use crate::modules::game_wired::variables::{self as vars, TARGET_USER};
use crate::modules::game_wired::varpick::{PickFilter, PickerEvent, VariablePicker};
use super::{Env, disable, set_caption, set_visible};

const ENTITY_TYPE_PET: i32 = 2;
const ENTITY_TYPE_RENTABLE_BOT: i32 = 4;
const LOADING_ICON: &str = "searching_icon";
const BUBBLE: &str = "create_var_bubble";
const PICKER_CONTAINER: &str = "var_picker_container";
pub const VALUE_INPUT: &str = "value_input";

pub enum HolderAction {
    NeedVariables,
    FocusValue(String),
    Picker(PickerEvent),
}

pub struct HolderView {
    pub window: Window,
    pub table: Table<ValueRow>,
    pub picker: VariablePicker,
    data: Option<PermanentVariables>,
    variables: AHashMap<String, WiredVariable>,
    shown: bool,
    pub value: String,
    pub relayout: bool,
    rendered: (i32, i32),
}

impl HolderView {
    pub fn new(layout: &Node, table: &Node, picker: &Node, env: &Env) -> Self {
        let columns = vec![
            Column::new(env.loc("wiredmenu.inspection.variables.variable"), 0.65, Align::None),
            Column::new(env.loc("wiredmenu.inspection.variables.value"), 0.35, Align::Right),
        ];
        let mut window = Window::new(layout.clone());
        window.visible = false;
        let width = window.root.find(PICKER_CONTAINER).map_or(0, |n| n.rect.w);
        if let Some(preview) = window.root.find_mut("preview") {
            let slot = Node {
                kind: "bitmap".into(),
                name: super::view::PREVIEW_SLOT.into(),
                rect: ui::skin::Rect::new(0, 0, preview.rect.w, preview.rect.h),
                ..Node::default()
            };
            preview.children.insert(0, slot);
        }
        set_visible(&mut window.root, BUBBLE, false);
        Self {
            window,
            table: Table::new(table, "det_", columns, true, true),
            picker: VariablePicker::new(picker, width),
            data: None,
            variables: AHashMap::default(),
            shown: false,
            value: "0".into(),
            relayout: true,
            rendered: (0, 0),
        }
    }

    pub fn is_showing(&self) -> bool {
        self.shown
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.window.visible = false;
        self.picker.escape();
    }

    pub fn on_data(&mut self, env: &Env, data: PermanentVariables, all: &[WiredVariable], screen: (i32, i32)) {
        self.data = Some(data);
        self.variables = all.iter().map(|v| (v.id.clone(), v.clone())).collect();
        self.update_table(env);
        self.update_info(env);
        self.update_buttons(env);
        set_visible(&mut self.window.root, LOADING_ICON, false);
        self.table.reset_scrolling_next_update();
        if !self.shown {
            self.shown = true;
            self.window.visible = true;
            self.window.center(screen);
        }
        self.relayout = true;
    }

    pub fn preview(&self) -> Option<(bool, &str)> {
        let d = self.data.as_ref()?;
        Some((d.entity_type == ENTITY_TYPE_PET, d.entity_figure.as_str()))
    }

    fn update_table(&mut self, env: &Env) {
        let Some(data) = self.data.as_ref() else { return };
        let mut list: Vec<(WiredVariable, i32)> = data
            .storage
            .iter()
            .filter_map(|s| s.variable_id.as_ref().and_then(|id| self.variables.get(id)).map(|v| (v.clone(), s.value)))
            .collect();
        list.sort_by(|a, b| vars::compare(&a.0, &b.0));
        let texts = ValueTexts::new(env);
        let rows = list
            .into_iter()
            .filter(|(v, _)| !v.invisible)
            .map(|(v, value)| {
                let editable = env.write && v.has_value && v.can_write_value;
                ValueRow::new(v, value, editable, false, texts.clone())
            })
            .collect();
        self.table.set_rows(rows, env.now);
    }

    fn update_info(&mut self, env: &Env) {
        let Some(d) = self.data.as_ref() else {
            set_caption(&mut self.window.root, "info_box_text", "");
            return;
        };
        let (id, owner_id) = (d.entity_id.to_string(), d.owner_id.to_string());
        let text = match d.entity_type {
            ENTITY_TYPE_USER => env.loc_with("wiredmenu.variable_management_detail.info.user", &[("name", &d.entity_name), ("id", &id)]),
            ENTITY_TYPE_PET => env.loc_with(
                "wiredmenu.variable_management_detail.info.pet",
                &[("name", &d.entity_name), ("id", &id), ("owner_name", &d.owner_name), ("owner_id", &owner_id)],
            ),
            ENTITY_TYPE_RENTABLE_BOT => env.loc_with(
                "wiredmenu.variable_management_detail.info.bot",
                &[("name", &d.entity_name), ("id", &id), ("owner_name", &d.owner_name), ("owner_id", &owner_id)],
            ),
            _ => return,
        };
        set_caption(&mut self.window.root, "info_box_text", text);
        let region = d.entity_type != ENTITY_TYPE_PET && d.entity_id != -1;
        set_visible(&mut self.window.root, "avatar_preview_region", region);
    }

    pub fn update_buttons(&mut self, env: &Env) {
        let (mut delete, mut add) = (false, false);
        if env.write {
            delete = self.table.selected().is_some_and(|r| r.variable.can_create_and_delete);
            add = true;
        }
        disable(&mut self.window.root, "delete_var_btn", !delete);
        disable(&mut self.window.root, "add_var_btn", !add);
    }

    fn loading(&mut self) {
        set_visible(&mut self.window.root, LOADING_ICON, true);
    }

    fn send_set(&mut self, env: &mut Env, variable_id: &str, value: i32, action: i32) {
        let Some(d) = self.data.as_ref() else { return };
        let (kind, id) = (d.entity_type, d.entity_id);
        env.send("WiredSetUserPermanentVariable", |w| {
            w.int(kind).int(id).str(variable_id).int(value).int(action);
        });
        self.loading();
    }

    pub fn edit(&mut self, env: &mut Env, row: usize, column: usize, value: &str) {
        if column != 1 || !env.write {
            return;
        }
        let Some(v) = self.table.rows().get(row).map(|r| r.variable.clone()) else { return };
        if !v.has_value || !v.can_write_value {
            return;
        }
        let parsed = vars::int_from_string(value, i32::MIN, true);
        if parsed != i32::MIN {
            self.send_set(env, &v.id, parsed, VARIABLE_ACTION_SET_VALUE);
        }
    }

    pub fn open_bubble(&mut self, all: &[WiredVariable], room: i32, history: &crate::modules::game_wired::varpick::History) {
        let held = self.data.as_ref().map(|d| d.storage.iter().filter_map(|s| s.variable_id.clone()).collect()).unwrap_or_default();
        self.picker.init(all, PickFilter::Creatable { held, persisted_only: true }, "", TARGET_USER);
        self.picker.set_history(room, history);
        disable(&mut self.window.root, "create_var_btn", true);
        set_visible(&mut self.window.root, BUBBLE, true);
        self.refresh_picker();
    }

    pub fn refresh_picker(&mut self) {
        let Some(container) = self.window.root.find_mut(PICKER_CONTAINER) else { return };
        container.children = vec![self.picker.inline(container.rect.w)];
        set_caption(&mut self.window.root, VALUE_INPUT, self.value.clone());
        self.relayout = true;
    }

    pub fn picker_changed(&mut self, v: Option<&WiredVariable>) {
        disable(&mut self.window.root, "value_setting", v.is_some_and(|v| !v.has_value));
        disable(&mut self.window.root, "create_var_btn", v.is_none());
        self.refresh_picker();
    }

    pub fn picker_anchor(&self) -> Option<ui::skin::Rect> {
        self.window.rect_of(PICKER_CONTAINER)
    }

    pub fn press(&mut self, env: &Env, path: &[String]) {
        for e in self.table.press_or_away(path) {
            if matches!(e, TableEvent::Selected(_)) {
                self.update_buttons(env);
            }
        }
    }

    pub fn click(&mut self, env: &mut Env, path: &[String]) -> Option<HolderAction> {
        let name = path.last()?.clone();
        let inside = path.iter().any(|p| p == BUBBLE) || name == "add_var_btn";
        if !inside && self.window.root.find(BUBBLE).is_some_and(|b| b.visible) {
            set_visible(&mut self.window.root, BUBBLE, false);
            self.relayout = true;
        }
        if self.window.root.find(&name).is_some_and(|n| n.state == State::Disabled) {
            return None;
        }
        match name.as_str() {
            "header_button_close" => self.hide(),
            "refresh_btn" => {
                let (kind, id) = self.data.as_ref().map(|d| (d.entity_type, d.entity_id))?;
                env.send("WiredGetUserPermanentVariables", |w| {
                    w.int(kind).int(id);
                });
                self.loading();
            }
            "avatar_preview_region" => {
                let id = self.data.as_ref()?.entity_id;
                env.send("GetExtendedProfile", |w| {
                    w.int(id).bool(true);
                });
            }
            "delete_var_btn" => {
                let v = self.table.selected()?.variable.clone();
                if env.write && v.can_create_and_delete {
                    self.send_set(env, &v.id, 0, VARIABLE_ACTION_DELETE);
                }
            }
            "add_var_btn" => {
                if self.window.root.find(BUBBLE).is_some_and(|b| b.visible) {
                    set_visible(&mut self.window.root, BUBBLE, false);
                    self.relayout = true;
                } else {
                    return Some(HolderAction::NeedVariables);
                }
            }
            "create_var_btn" => {
                let v = self.picker.selected()?;
                self.picker.finalize(env.history());
                let value = if v.has_value { vars::int_from_string(&self.value, 0, false) } else { 0 };
                self.send_set(env, &v.id, value, VARIABLE_ACTION_CREATE);
                set_visible(&mut self.window.root, BUBBLE, false);
                self.value = "0".into();
                self.refresh_picker();
            }
            VALUE_INPUT => return Some(HolderAction::FocusValue(self.value.clone())),
            "input_field_region" | crate::modules::game_wired::varpick::INPUT => {
                let anchor = self.picker_anchor()?;
                let event = self.picker.expand(anchor, &|k: &str| env.loc(k));
                self.refresh_picker();
                return Some(HolderAction::Picker(event));
            }
            _ => {}
        }
        None
    }

    pub fn draw_tables(&mut self, ui: &crate::content::UiContent, text: &mut crate::engine::text::TextCache, now: f64) {
        let Some(container) = self.window.root.find("variable_values_table_container") else { return };
        let size = (container.rect.w, container.rect.h);
        let snapshot = container.clone();
        self.table.sync_scroll(&snapshot);
        self.table.animate(now);
        if !self.table.is_dirty() && size == self.rendered {
            return;
        }
        if let Some(target) = self.window.root.find_mut("variable_values_table_container") {
            self.table.render(target, now, |n: &Node| crate::windows::text_width(ui, text, n));
            self.rendered = size;
            self.relayout = true;
        }
    }
}
