use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 2] = ["AvatarEffectActivated", "AvatarEffectSelected"];
const OWN_UNIT: i32 = 0;
const NO_EFFECT: i32 = 0;
const EFFECTS: [(i32, i32, i32, i32); 3] = [(12, 3600, 2, -1), (4, 86400 * 3, 0, 86000), (25, 600, 1, -1)];

#[derive(Debug, Clone, Default)]
pub struct DemoEffects;

impl DemoEffects {
    pub fn send_login(out: &mut impl Sink) -> Result<(), String> {
        out.send("AvatarEffects", |w| {
            w.int(EFFECTS.len() as i32);
            for (kind, duration, inactive, seconds_left) in EFFECTS {
                w.int(kind).int(0).int(duration).int(inactive).int(seconds_left).bool(false);
            }
        })
    }

    pub fn handle(out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        let kind = r.int().unwrap_or(-1);
        match name {
            "AvatarEffectActivated" => {
                let duration = EFFECTS.iter().find(|e| e.0 == kind).map_or(0, |e| e.1);
                out.send("AvatarEffectActivated", |w| {
                    w.int(kind).int(duration).bool(false);
                })
            }
            _ => out.send("AvatarEffect", |w| {
                w.int(OWN_UNIT).int(if kind < 0 { NO_EFFECT } else { kind }).int(0);
            }),
        }
    }
}
