use proto::wire::Reader;

use super::room::Sink;

pub const HANDLED: [&str; 5] = ["GetWardrobe", "SaveWardrobeOutfit", "GetHotLooks", "UpdateFigureData", "GetUserNftWardrobe"];
const WARDROBE_ENABLED: i32 = 1;
const OWN_UNIT: i32 = 0;
const HOT_LOOKS: [(&str, &str); 5] = [
    ("M", "hr-3090-40.hd-180-14.ch-3030-1408.lg-3023-90.sh-905-66"),
    ("M", "hr-145-34.hd-207-10.ch-3109-91.lg-3078-66.sh-906-1408.ha-1010-90"),
    ("M", "hr-125-35.hd-205-1.ch-210-66.lg-3088-68.sh-908-72.ea-1406-1"),
    ("F", "hr-550-36.hd-620-14.ch-680-1408.lg-715-90.sh-905-66"),
    ("F", "hr-676-31.hd-626-10.ch-3112-91.lg-3078-66.sh-740-72.he-1608-1"),
];
const NFTS: [(&str, &str, &str, &str, &str); 2] = [
    ("101", "hr-3025-32.hd-190-8.ch-3111-73.lg-3116-1320.sh-3068-90", "M", "demo-token-1", "habbo:avatar"),
    ("102", "hr-596-37.hd-610-12.ch-3113-72.lg-3201-66.sh-907-1408", "F", "demo-token-2", "habbo:clothes"),
];

#[derive(Debug, Clone, Default)]
pub struct DemoClothing {
    outfits: Vec<(i32, String, String)>,
}

impl DemoClothing {
    pub fn send_owned_sets(out: &mut impl Sink) -> Result<(), String> {
        out.send("FigureSetIds", |w| {
            w.int(0).int(0);
        })
    }

    pub fn handle(&mut self, out: &mut impl Sink, name: &str, r: &mut Reader) -> Result<(), String> {
        match name {
            "GetWardrobe" => {
                let outfits = self.outfits.clone();
                out.send("Wardrobe", |w| {
                    w.int(WARDROBE_ENABLED).int(outfits.len() as i32);
                    for (slot, figure, gender) in &outfits {
                        w.int(*slot).str(figure).str(gender);
                    }
                })
            }
            "SaveWardrobeOutfit" => {
                let (slot, figure, gender) = (r.int().unwrap_or(0), r.string().unwrap_or_default(), r.string().unwrap_or_default());
                self.outfits.retain(|(s, _, _)| *s != slot);
                self.outfits.push((slot, figure, gender));
                Ok(())
            }
            "GetHotLooks" => out.send("HotLooks", |w| {
                w.int(HOT_LOOKS.len() as i32);
                for (gender, figure) in HOT_LOOKS {
                    w.str(gender).str(figure);
                }
            }),
            "UpdateFigureData" => {
                let (gender, figure) = (r.string().unwrap_or_default(), r.string().unwrap_or_default());
                out.send("FigureUpdate", |w| {
                    w.str(&figure).str(&gender);
                })?;
                out.send("UserChange", |w| {
                    w.int(OWN_UNIT).str(&figure).str(&gender.to_lowercase()).str("").int(0);
                })
            }
            "GetUserNftWardrobe" => out.send("UserNftWardrobe", |w| {
                w.int(NFTS.len() as i32);
                for (id, figure, gender, token, contract) in NFTS {
                    w.str(id).str(figure).str(gender).str(token).str(contract);
                }
            }),
            _ => Ok(()),
        }
    }
}
