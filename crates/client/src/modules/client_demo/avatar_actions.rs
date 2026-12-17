use super::room::Sink;

const TYPIST: i32 = 2;
const SLEEPER: i32 = 5;
const SIGN_HOLDER: (i32, (i32, i32), i32) = (5, (12, 4), 2);
const PLAYER: i32 = 1;
const OWN: i32 = 0;
const BLOW_EVERY: u32 = 4;
const SIGN_EVERY: u32 = 8;
const NUMBER_EVERY: u32 = 8;
const BLOW: i32 = 2;
const SIGN: i32 = 11;

#[derive(Default)]
pub struct DemoAvatarActions {
    ticks: u32,
}

impl DemoAvatarActions {
    pub fn enter(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.ticks = 0;
        out.send("UserTyping", |w| {
            w.int(TYPIST).int(1);
        })?;
        out.send("Sleep", |w| {
            w.int(SLEEPER).bool(true);
        })?;
        self.sign(out)
    }

    pub fn tick(&mut self, out: &mut impl Sink) -> Result<(), String> {
        self.ticks += 1;
        if self.ticks.is_multiple_of(BLOW_EVERY) {
            out.send("Expression", |w| {
                w.int(TYPIST).int(BLOW);
            })?;
        }
        if self.ticks.is_multiple_of(SIGN_EVERY) {
            self.sign(out)?;
        }
        if self.ticks.is_multiple_of(NUMBER_EVERY) {
            let value = (self.ticks / NUMBER_EVERY) as i32 % 5 + 1;
            out.send("GamePlayerValue", |w| {
                w.int(PLAYER).int(value);
            })?;
        }
        Ok(())
    }

    pub fn own_typing(&self, out: &mut impl Sink, typing: bool) -> Result<(), String> {
        out.send("UserTyping", |w| {
            w.int(OWN).int(i32::from(typing));
        })
    }

    fn sign(&self, out: &mut impl Sink) -> Result<(), String> {
        let (index, (x, y), dir) = SIGN_HOLDER;
        out.send("UserUpdate", |w| {
            w.int(1).int(index).int(x).int(y).str("0.0").int(dir).int(dir).int(0).str(&format!("/sign {SIGN}/")).int(0);
        })
    }
}
