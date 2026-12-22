use assets::gamedata::Variables;
use proto::messages::{
    LoginActions, NewUserGift, NewUserGiftStep, NewUserProduct, OfferReward, PhoneCollection, PhoneCollectionState, PhoneResult,
    PhoneStatus, write_new_user_gifts,
};
use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 8] = [
    "NewUserExperienceGetGifts",
    "SetPhoneNumberVerificationStatus",
    "TryPhoneNumber",
    "VerifyCode",
    "ResetPhoneNumberState",
    "SelectInitialRoom",
    "HasClaimedProduct",
    "ClaimProduct",
];

const SCENES: &str = "demo.newcomer";
const PHONE: &str = "phone";
const FIRST_STEPS: i32 = 2;
const RESET_WAIT_MS: i32 = 30_000;
const VALID_CODE: &str = "DEMO";
const MISTYPED_PREFIX: char = '0';
const HOME_ROOM: i32 = 1;
const CLAIMED: i32 = 0;
const WINNER_FIGURE: &str = "hr-515-45.hd-600-1.ch-635-70.lg-716-66.sh-735-68";
const PHONE_TEXTS: &str = r#"phone.number.collect.title=Verify your account
phone.number.collect.summary=Tell us your phone number and we will send you a code.<br><br>It is only used to <b>verify</b> this invented account.
phone.number.collect.select.country=Select your country
phone.number.collect.input.number=Your phone number
phone.number.collect.input.init.text=Type it here
phone.number.collect.send.button=Send me the code
phone.number.collect.skip=Not now
phone.number.collect.never.again=Never ask again
phone.number.collect.countries={"AR":"Argentina","BR":"Brazil","CL":"Chile","DE":"Germany","ES":"Spain","FI":"Finland","FR":"France","IT":"Italy","MX":"Mexico","NL":"Netherlands","PT":"Portugal","TR":"Turkey"}
phone.number.collect.error.6=That number does not look right.
phone.number.never.again.confirm.title=Are you sure?
phone.number.never.again.confirm.text=We will not ask you for your number again.
phone.number.verify.title=Type the code
phone.number.verify.enter.verification.code=We have sent you a code
phone.number.verify.input.init.text=Your code
phone.number.verify.try=Verify
phone.number.verify.did.not.receive.code=I have not received it
phone.number.verify.wait.remaining=You can ask for another code in {0} seconds
phone.number.verify.error.4=That is not the code.
"#;

type Sent = Result<(), String>;

#[derive(Debug, Clone, Default)]
pub struct DemoNewcomers {
    scenes: String,
}

pub fn write_texts(variables: &Variables, texts: &mut Variables) {
    if DemoNewcomers::new(variables).plays(PHONE) {
        texts.extend(PHONE_TEXTS);
    }
}

fn gift(thumbnail: &str, codes: &[(&str, &str)]) -> NewUserGift {
    let product = |&(code, key): &(&str, &str)| NewUserProduct { code: code.into(), text_key: (!key.is_empty()).then(|| key.into()) };
    NewUserGift { thumbnail: Some(thumbnail.into()), products: codes.iter().map(product).collect() }
}

fn gifts() -> Vec<NewUserGiftStep> {
    let pets = [("nux.gift.cat", "nux/cat.png"), ("nux.gift.dog", "nux/dog.png"), ("nux.gift.pig", "nux/pig.png")];
    let step = |step, gifts| NewUserGiftStep { day: 1, step, gifts };
    vec![
        step(1, pets.iter().map(|(key, picture)| gift(picture, &[("pet", key)])).collect()),
        step(2, vec![gift("nux/fridge.png", &[("fridge", ""), ("pet", "nux.gift.cat")]), gift("nux/chair.png", &[("chair_basic", "")])]),
    ]
}

impl DemoNewcomers {
    pub fn new(variables: &Variables) -> Self {
        Self { scenes: variables.get(SCENES).unwrap_or_default() }
    }

    fn plays(&self, scene: &str) -> bool {
        self.scenes.split(',').any(|name| name == scene)
    }

    pub fn actions(&self) -> LoginActions {
        LoginActions { change_name: self.plays("name"), select_room: self.plays("room") }
    }

    pub fn level(&self) -> i32 {
        if self.plays("lobby") { FIRST_STEPS } else { 0 }
    }

    pub fn is_locked(&self) -> bool {
        self.plays("locked")
    }

    pub fn send_login(&self, out: &mut impl Sink) -> Sent {
        if self.plays("gifts") {
            out.send("NewUserExperienceGiftOffer", |w| write_new_user_gifts(w, &gifts()))?;
        }
        if self.plays("returning") {
            out.send("NewUserExperienceNotComplete", |_| {})?;
        }
        if self.plays(PHONE) {
            Self::send_state(out, PhoneStatus::NonExisting, PhoneCollection::NonExisting)?;
        }
        if self.plays("reward") {
            for (content_type, class_id, name) in [("s", 17, "A chair of the demo"), ("h", 1, "Three club days")] {
                let reward = OfferReward { content_type: content_type.into(), class_id, name: name.into(), description: String::new() };
                out.send("OfferRewardDelivered", |w| reward.write(w))?;
            }
        }
        if self.plays("hunt") {
            out.send("TreasureHuntUpdate", |w| {
                w.str("wf15").int(2).int(5).bool(false);
            })?;
            out.send("TreasureHuntFirstWinner", |w| {
                w.str("wf15").int(2).str("DemoChampion").str(WINNER_FIGURE).str("F");
            })?;
        }
        Ok(())
    }

    fn send_state(out: &mut impl Sink, phone: PhoneStatus, collection: PhoneCollection) -> Sent {
        out.send("PhoneCollectionState", |w| PhoneCollectionState { phone, collection, reset_wait_ms: RESET_WAIT_MS }.write(w))
    }

    pub fn handle(&self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Sent {
        match name {
            "TryPhoneNumber" => {
                let mistyped = r.string().is_err() || r.string().unwrap_or_default().starts_with(MISTYPED_PREFIX);
                let status = if mistyped { PhoneStatus::NumberMistyped } else { PhoneStatus::TokenSent };
                out.send("TryPhoneNumberResult", |w| PhoneResult { status, reset_wait_ms: RESET_WAIT_MS }.write(w))
            }
            "VerifyCode" => {
                let status =
                    if r.string().is_ok_and(|code| code == VALID_CODE) { PhoneStatus::Verified } else { PhoneStatus::TokenMismatch };
                out.send("TryVerificationCodeResult", |w| PhoneResult { status, reset_wait_ms: RESET_WAIT_MS }.write(w))
            }
            "ResetPhoneNumberState" => Self::send_state(out, PhoneStatus::NonExisting, PhoneCollection::NonExisting),
            "SelectInitialRoom" => out.send("SelectInitialRoom", |w| {
                w.short(0).int(HOME_ROOM);
            }),
            "HasClaimedProduct" => {
                let claim = r.string().unwrap_or_default();
                out.send("HasClaimedProductResponse", |w| {
                    w.str(&claim).bool(false);
                })
            }
            "ClaimProduct" => {
                let claim = r.string().unwrap_or_default();
                out.send("ClaimProductResult", |w| {
                    w.str(&claim).int(CLAIMED);
                })
            }
            _ => Ok(()),
        }
    }
}
