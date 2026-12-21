use crate::wire::{Reader, WireResult, Writer};

pub const UI_NOTIFICATION: i16 = 0;
pub const UI_WARNING: i16 = 1;
pub const UI_CONFIRMATION: i16 = 2;
pub const UI_KEYBOARD: i16 = 3;
pub const UI_CUTSCENE: i16 = 5;
pub const UI_INPUT_ACCEPTED: i32 = 0;
const DEFAULT_KEYS: [i32; 5] = [37, 38, 39, 40, 32];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredUiOption {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUiConfiguration {
    pub furni_id: i32,
    pub kind: i16,
    pub unique_group_override_id: String,
    pub title: String,
    pub body: String,
    pub primary_button_label: String,
    pub secondary_button_label: String,
    pub show_secondary_button: bool,
    pub keys: Vec<i32>,
    pub bind_wasd_to_arrows: bool,
    pub repeat_trigger_when_pressed: bool,
    pub ui_id: String,
    pub options: Vec<WiredUiOption>,
}

impl Default for WiredUiConfiguration {
    fn default() -> Self {
        Self {
            furni_id: 0,
            kind: UI_NOTIFICATION,
            unique_group_override_id: String::new(),
            title: String::new(),
            body: String::new(),
            primary_button_label: String::new(),
            secondary_button_label: String::new(),
            show_secondary_button: false,
            keys: DEFAULT_KEYS.to_vec(),
            bind_wasd_to_arrows: true,
            repeat_trigger_when_pressed: true,
            ui_id: String::new(),
            options: Vec::new(),
        }
    }
}

impl WiredUiConfiguration {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let mut c = Self { furni_id: r.int()?, kind: r.short()?, unique_group_override_id: r.string()?, title: r.string()?, ..Self::default() };
        match c.kind {
            UI_NOTIFICATION | UI_WARNING | UI_CONFIRMATION => {
                c.body = r.string()?;
                c.primary_button_label = r.string()?;
                c.show_secondary_button = c.kind == UI_CONFIRMATION || (c.kind == UI_WARNING && r.bool()?);
                if c.show_secondary_button {
                    c.secondary_button_label = r.string()?;
                }
            }
            UI_KEYBOARD => {
                c.keys = (0..r.int()?.max(0)).map(|_| r.int()).collect::<WireResult<_>>()?;
                c.bind_wasd_to_arrows = r.bool()?;
                c.repeat_trigger_when_pressed = r.bool()?;
            }
            UI_CUTSCENE => {
                c.ui_id = r.string()?;
                c.options = (0..r.int()?.max(0)).map(|_| Ok(WiredUiOption { id: r.string()?, text: r.string()? })).collect::<WireResult<_>>()?;
            }
            _ => {}
        }
        Ok(c)
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).short(self.kind).str(&self.unique_group_override_id).str(&self.title);
        match self.kind {
            UI_NOTIFICATION => {
                w.str(&self.body).str(&self.primary_button_label);
            }
            UI_CONFIRMATION => {
                w.str(&self.body).str(&self.primary_button_label).str(&self.secondary_button_label);
            }
            UI_WARNING => {
                w.str(&self.body).str(&self.primary_button_label).bool(self.show_secondary_button);
                if self.show_secondary_button {
                    w.str(&self.secondary_button_label);
                }
            }
            UI_KEYBOARD => {
                w.int(self.keys.len() as i32);
                for key in &self.keys {
                    w.int(*key);
                }
                w.bool(self.bind_wasd_to_arrows).bool(self.repeat_trigger_when_pressed);
            }
            UI_CUTSCENE => {
                w.str(&self.ui_id).int(self.options.len() as i32);
                for o in &self.options {
                    w.str(&o.id).str(&o.text);
                }
            }
            _ => {}
        }
    }

    pub fn input_prefix(&self) -> String {
        match self.kind {
            UI_NOTIFICATION => "notification".into(),
            UI_WARNING => "warning".into(),
            UI_CONFIRMATION => "confirmation".into(),
            UI_KEYBOARD => "keyboard".into(),
            UI_CUTSCENE => format!("cutscene.{}", self.ui_id),
            _ => String::new(),
        }
    }

    pub fn option_input_name(&self, index: usize) -> String {
        match self.options.get(index) {
            Some(o) if !o.id.is_empty() => o.id.clone(),
            _ => (index + 1).to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredUiInputResult {
    pub furni_id: i32,
    pub request_id: i32,
    pub input: String,
    pub result: i32,
    pub value: String,
}

impl WiredUiInputResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, request_id: r.int()?, input: r.string()?, result: r.int()?, value: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.request_id).str(&self.input).int(self.result).str(&self.value);
    }
}

pub fn write_ui_input(w: &mut Writer, furni_id: i32, request_id: i32, input: &str, value: &str) {
    w.int(furni_id).int(request_id).str(input).str(value);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WiredUiSaveConfigurationResult {
    pub furni_id: i32,
    pub error_code: i32,
}

impl WiredUiSaveConfigurationResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, error_code: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.error_code);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WiredUiGetConfiguration(pub i32);

impl crate::messages::Outgoing for WiredUiGetConfiguration {
    const NAME: &'static str = "WiredUiGetConfiguration";
    fn write(&self, w: &mut Writer) {
        w.int(self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUiSaveConfiguration(pub WiredUiConfiguration);

impl crate::messages::Outgoing for WiredUiSaveConfiguration {
    const NAME: &'static str = "WiredUiSaveConfiguration";
    fn write(&self, w: &mut Writer) {
        self.0.write(w);
    }
}
