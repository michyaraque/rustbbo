use proto::messages::{UI_CONFIRMATION, UI_CUTSCENE, UI_KEYBOARD, UI_NOTIFICATION, UI_WARNING, WiredUiConfiguration, WiredUiOption};

use super::DemoRoom;

pub const WIRED_UI: &str = "demo.wired_ui";
pub const WIRED_UI_CONFIG: &str = "demo.wired_ui_config";
pub(super) const WIRED_UI_FURNI: i32 = 1043;

fn demo_wired_ui(kind: &str) -> Option<WiredUiConfiguration> {
    let dialog = |kind, show| WiredUiConfiguration {
        furni_id: WIRED_UI_FURNI,
        kind,
        title: "-- DEMO --".into(),
        body: "A [b]wired[/b] dialog shown by the [red]demo hotel[/red].\rIts [u]buttons[/u] send their input to the room & [i]close it[/i].".into(),
        show_secondary_button: show,
        ..WiredUiConfiguration::default()
    };
    match kind {
        "notification" => Some(dialog(UI_NOTIFICATION, false)),
        "warning" => Some(dialog(UI_WARNING, true)),
        "confirmation" => Some(dialog(UI_CONFIRMATION, true)),
        "cutscene" => Some(WiredUiConfiguration {
            furni_id: WIRED_UI_FURNI,
            kind: UI_CUTSCENE,
            title: "-- DEMO -- Where to next?".into(),
            ui_id: "demo".into(),
            options: ["Walk to the door", "Stay for a while", "Ask Alma", "Ask Nico", "Leave the room", "Wait"]
                .iter()
                .map(|t| WiredUiOption { id: String::new(), text: (*t).into() })
                .collect(),
            ..WiredUiConfiguration::default()
        }),
        "keyboard" => Some(WiredUiConfiguration {
            furni_id: WIRED_UI_FURNI,
            kind: UI_KEYBOARD,
            title: "-- DEMO --".into(),
            ..WiredUiConfiguration::default()
        }),
        _ => Some(WiredUiConfiguration {
            keys: kind.strip_prefix("keyboard:")?.split('+').filter_map(|key| key.parse().ok()).collect(),
            ..demo_wired_ui("keyboard")?
        }),
    }
}

impl DemoRoom {
    pub fn with_wired_ui_config(mut self, kind: &str) -> Self {
        self.wired_ui_config = demo_wired_ui(kind);
        self
    }

    pub fn with_wired_ui(mut self, kind: &str) -> Self {
        self.wired_ui = demo_wired_ui(kind);
        self
    }
}
