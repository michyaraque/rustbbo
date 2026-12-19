use proto::messages::{UI_CONFIRMATION, UI_CUTSCENE, UI_KEYBOARD};

pub const CLOSE: &str = "close";
pub const PRIMARY: &str = "primary";
pub const SECONDARY: &str = "secondary";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Dialog { busy: bool, request: i32 },
    Cutscene { request: i32 },
    Keyboard,
}

impl Pending {
    pub fn for_kind(kind: i16) -> Self {
        match kind {
            UI_KEYBOARD => Self::Keyboard,
            UI_CUTSCENE => Self::Cutscene { request: 0 },
            _ => Self::Dialog { busy: false, request: 0 },
        }
    }

    pub fn reset(&mut self) {
        *self = match self {
            Self::Dialog { .. } => Self::Dialog { busy: false, request: 0 },
            Self::Cutscene { .. } => Self::Cutscene { request: 0 },
            Self::Keyboard => Self::Keyboard,
        };
    }

    pub fn begin(&mut self, visible: bool, request: i32) -> bool {
        match self {
            Self::Dialog { busy, request: pending } => {
                if !visible || *busy {
                    return false;
                }
                *busy = true;
                *pending = request;
                true
            }
            Self::Cutscene { request: pending } => {
                if !visible || *pending != 0 {
                    return false;
                }
                *pending = request;
                true
            }
            Self::Keyboard => visible,
        }
    }

    pub fn finish(&mut self, request: i32, accepted: bool) -> bool {
        match self {
            Self::Dialog { busy, request: pending } if *pending == request => {
                *pending = 0;
                *busy = false;
                false
            }
            Self::Cutscene { request: pending } if *pending == request => {
                *pending = 0;
                accepted
            }
            _ => false,
        }
    }

    pub fn idle(&self) -> bool {
        match self {
            Self::Cutscene { request } => *request == 0,
            _ => true,
        }
    }
}

pub fn hides_on_local_result(kind: i16, input: &str) -> bool {
    input == CLOSE || kind <= UI_CONFIRMATION || kind == UI_CUTSCENE
}

pub fn resolves_locally(kind: i16, prefix: &str, input: &str, server_inputs: &[String]) -> bool {
    let name = format!("{prefix}.{input}");
    kind == UI_KEYBOARD || !server_inputs.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::{UI_NOTIFICATION, UI_WARNING};

    #[test]
    fn a_dialog_waits_for_its_result_before_taking_another_click() {
        let mut p = Pending::for_kind(UI_WARNING);
        assert!(!p.begin(false, 1));
        assert!(p.begin(true, 2) && !p.begin(true, 3));
        assert!(!p.finish(3, true));
        assert!(!p.begin(true, 4));
        p.finish(2, true);
        assert!(p.begin(true, 5));
    }

    #[test]
    fn a_cutscene_hides_once_its_pending_choice_is_accepted() {
        let mut p = Pending::for_kind(UI_CUTSCENE);
        assert!(p.begin(true, 7) && !p.idle());
        assert!(!p.finish(8, true));
        assert!(p.finish(7, true) && p.idle());
        assert!(p.begin(true, 9) && !p.finish(9, false));
    }

    #[test]
    fn inputs_the_server_listens_to_wait_for_its_answer() {
        let server = vec!["confirmation.primary".to_string(), "cutscene.intro.2".to_string()];
        assert!(!resolves_locally(UI_CONFIRMATION, "confirmation", PRIMARY, &server));
        assert!(resolves_locally(UI_CONFIRMATION, "confirmation", SECONDARY, &server));
        assert!(!resolves_locally(UI_CUTSCENE, "cutscene.intro", "2", &server));
        assert!(resolves_locally(UI_KEYBOARD, "keyboard", "key_a", &server));
        assert!(hides_on_local_result(UI_NOTIFICATION, PRIMARY) && hides_on_local_result(UI_KEYBOARD, CLOSE));
        assert!(!hides_on_local_result(UI_KEYBOARD, "key_a"));
    }
}
