use assets::gamedata::Gamedata;
use proto::messages::QuestData;

const QUESTING_URL: &str = "${image.library.questing.url}";
const SEASONAL_PREFIX: &str = "seasonalQuestCalendar.campaignPrefix";
const QUESTS_WITH_PROMPTS: [&str; 5] = ["MOVEITEM", "ENTEROTHERSROOM", "CHANGEFIGURE", "FINDLIFEGUARDTOWER", "SCRATCHAPET"];
const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_IN_DAY: i64 = 24 * SECONDS_PER_HOUR;
const SECONDS_PER_MONTH: i64 = 30 * SECONDS_IN_DAY;
const SECONDS_IN_YEAR: i64 = 365 * SECONDS_IN_DAY;
const FRIENDLY_LIMIT: i64 = 3;
const SEASONAL_CURRENCY_ICONS: [(&str, (i32, i32)); 21] = [
    ("snowflakes", (88, 27)),
    ("horseshoes", (31, 30)),
    ("nuts", (39, 38)),
    ("stars", (45, 44)),
    ("clouds", (46, 47)),
    ("plain_pumpkins", (49, 50)),
    ("seashells", (55, 55)),
    ("flowers", (59, 58)),
    ("candy", (61, 60)),
    ("popsicles", (63, 62)),
    ("golden_fishes", (65, 64)),
    ("balloons", (67, 66)),
    ("pumpkins", (69, 68)),
    ("easter_eggs", (73, 72)),
    ("truffles", (75, 74)),
    ("blue_balloons", (77, 76)),
    ("mushrooms", (79, 78)),
    ("acorn", (81, 80)),
    ("coconuts", (83, 82)),
    ("cards", (85, 84)),
    ("letter", (87, 86)),
];

pub fn fill(text: &str, params: &[(&str, &str)]) -> String {
    let mut out = text.to_string();
    for &(name, value) in params {
        out = replace_ignore_case(&out, &format!("%{name}%"), value);
        let plural_head = format!("%{{{name}");
        if out.to_lowercase().contains(&plural_head.to_lowercase()) {
            let pick = match value.parse::<i32>() {
                Ok(0) => 0,
                Ok(1) => 1,
                _ => 2,
            };
            out = choose_plural(&out, &plural_head, pick);
            out = out.replace("%%", value);
        }
    }
    out
}

fn replace_ignore_case(text: &str, pattern: &str, value: &str) -> String {
    let lower = text.to_lowercase();
    let needle = pattern.to_lowercase();
    if needle.is_empty() || lower.len() != text.len() {
        return text.replace(pattern, value);
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (i, _) in lower.match_indices(&needle) {
        if i < last {
            continue;
        }
        out.push_str(&text[last..i]);
        out.push_str(value);
        last = i + needle.len();
    }
    out.push_str(&text[last..]);
    out
}

fn choose_plural(text: &str, head: &str, pick: usize) -> String {
    let lower = text.to_lowercase();
    let head_lower = head.to_lowercase();
    let mut out = String::new();
    let mut last = 0;
    let mut search = 0;
    while let Some(found) = lower[search..].find(&head_lower) {
        let start = search + found;
        let after = start + head.len();
        let Some(end) = text[after..].find('}').map(|e| after + e) else { break };
        let body = &text[after..end];
        let forms: Vec<&str> = body.strip_prefix('|').map(|b| b.splitn(3, '|').collect()).unwrap_or_default();
        if forms.len() == 3 {
            out.push_str(&text[last..start]);
            out.push_str(forms[pick]);
            last = end + 1;
        }
        search = end + 1;
    }
    out.push_str(&text[last..]);
    out
}

pub struct Locale<'a> {
    pub gamedata: &'a Gamedata,
}

impl<'a> Locale<'a> {
    pub fn new(gamedata: &'a Gamedata) -> Self {
        Self { gamedata }
    }

    pub fn get(&self, key: &str, default: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_else(|| default.to_string())
    }

    pub fn key(&self, key: &str) -> String {
        self.get(key, key)
    }

    pub fn with(&self, key: &str, default: &str, params: &[(&str, &str)]) -> String {
        match self.gamedata.texts.get(key) {
            Some(text) => fill(&text, params),
            None => default.to_string(),
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.gamedata.texts.get(key).is_some_and(|v| !v.is_empty())
    }

    pub fn property(&self, key: &str) -> String {
        self.gamedata.variables.get(key).unwrap_or_default()
    }

    pub fn flag(&self, key: &str) -> bool {
        self.gamedata.variables.get(key).is_some_and(|v| v == "true" || v == "1")
    }

    pub fn integer(&self, key: &str, default: i32) -> i32 {
        self.gamedata.variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }

    pub fn expand(&self, value: &str) -> String {
        self.gamedata.variables.expand(value)
    }

    pub fn quest_name(&self, q: &QuestData) -> String {
        self.key(&format!("{}.name", q.quest_key()))
    }

    pub fn quest_desc(&self, q: &QuestData) -> String {
        self.key(&format!("{}.desc", q.quest_key()))
    }

    pub fn quest_hint(&self, q: &QuestData) -> String {
        self.key(&format!("{}.hint", q.quest_key()))
    }

    pub fn search_tag(&self, q: &QuestData) -> String {
        search_tag(q, |key| self.get(key, ""))
    }

    pub fn campaign_name(&self, q: &QuestData) -> String {
        self.key(&format!("{}.name", q.campaign_key()))
    }

    pub fn activity_point_name(&self, kind: i32) -> String {
        let key = self.property(&format!("activitypoint.name.{kind}"));
        self.key(&key)
    }

    pub fn friendly_time(&self, seconds: i64, suffix: &str) -> String {
        let (key, amount) = if seconds > FRIENDLY_LIMIT * SECONDS_IN_YEAR {
            ("years", round_div(seconds, SECONDS_IN_YEAR))
        } else if seconds > FRIENDLY_LIMIT * SECONDS_PER_MONTH {
            ("months", round_div(seconds, SECONDS_PER_MONTH))
        } else if seconds > FRIENDLY_LIMIT * SECONDS_IN_DAY {
            ("days", round_div(seconds, SECONDS_IN_DAY))
        } else if seconds > FRIENDLY_LIMIT * SECONDS_PER_HOUR {
            ("hours", round_div(seconds, SECONDS_PER_HOUR))
        } else if seconds > FRIENDLY_LIMIT * SECONDS_PER_MINUTE {
            ("minutes", round_div(seconds, SECONDS_PER_MINUTE))
        } else {
            ("seconds", seconds)
        };
        let key = format!("friendlytime.{key}{suffix}");
        self.with(&key, &key, &[("amount", &amount.to_string())])
    }

    pub fn seasonal_prefix(&self) -> String {
        self.property(SEASONAL_PREFIX)
    }

    pub fn is_seasonal(&self, q: &QuestData) -> bool {
        let prefix = self.seasonal_prefix();
        !prefix.is_empty() && q.campaign_code.starts_with(&prefix)
    }

    pub fn questing_url(&self, file: &str) -> String {
        self.expand(&format!("{QUESTING_URL}{file}.png"))
    }

    pub fn quest_image(&self, q: &QuestData) -> String {
        let prompt = if has_prompts(q) { "_a" } else { "" };
        self.questing_url(&format!("{}_{}{}{prompt}", q.campaign_code, q.localization_code, q.image_version).to_lowercase())
    }

    pub fn prompt_image(&self, q: &QuestData, frame: &str) -> String {
        self.questing_url(&format!("{}_{}{}_{frame}", q.campaign_code, q.localization_code, q.image_version).to_lowercase())
    }

    pub fn campaign_image(&self, q: &QuestData) -> String {
        if self.is_seasonal(q) {
            return self.questing_url(&format!("{}_campaign_icon", self.seasonal_prefix()));
        }
        self.questing_url(&q.campaign_code)
    }

    pub fn currency_icon_style(&self, kind: i32, big: bool) -> i32 {
        let pick = |(large, small): (i32, i32)| if big { large } else { small };
        match kind {
            -1 | 7 => return pick((34, 35)),
            0 => return pick((32, 33)),
            3 => return pick((36, 37)),
            5 if self.flag("diamonds.enabled") => return pick((41, 42)),
            5 => return pick((53, 54)),
            1000 => return pick((56, 57)),
            1001 => return pick((70, 71)),
            101..=105 => {
                let name = self.property(&format!("seasonalcurrency.id.{kind}"));
                if let Some(&(_, (small, large))) = SEASONAL_CURRENCY_ICONS.iter().find(|(n, _)| *n == name) {
                    return if big { large } else { small };
                }
            }
            _ => {}
        }
        self.integer(&format!("currencyiconstyle.{}.{kind}", if big { "big" } else { "small" }), 0)
    }
}

fn round_div(value: i64, unit: i64) -> i64 {
    (value as f64 / unit as f64).round() as i64
}

fn search_tag(q: &QuestData, text: impl Fn(&str) -> String) -> String {
    let own = text(&search_tag_key(&q.quest_key()));
    if own.is_empty() { text(&search_tag_key(&q.campaign_key())) } else { own }
}

pub fn search_tag_key(prefix: &str) -> String {
    format!("{prefix}.searchtag")
}

pub fn has_prompts(q: &QuestData) -> bool {
    QUESTS_WITH_PROMPTS.contains(&q.localization_code.as_str())
}

#[cfg(test)]
mod tests {
    use assets::gamedata::Variables;

    use super::*;

    #[test]
    fn parameters_fill_case_insensitively_and_pick_plurals() {
        assert_eq!(fill("%AMOUNT% days", &[("amount", "4")]), "4 days");
        assert_eq!(fill("Progress: %progress%%", &[("progress", "50")]), "Progress: 50%");
        let plural = "%{AMOUNT|0 months|1 month|%% months}";
        assert_eq!(fill(plural, &[("amount", "0")]), "0 months");
        assert_eq!(fill(plural, &[("amount", "1")]), "1 month");
        assert_eq!(fill(plural, &[("amount", "7")]), "7 months");
    }

    #[test]
    fn search_tags_prefer_the_quest_over_its_campaign() {
        let texts = Variables::localization("quests.games.searchtag=play\nquests.games.ICE.searchtag=ice");
        let tag = |q: QuestData| search_tag(&q, |key| texts.get(key).unwrap_or_default());
        let quest = |code: &str| QuestData { campaign_code: "games".into(), localization_code: code.into(), ..QuestData::default() };
        assert_eq!(tag(quest("ICE")), "ice");
        assert_eq!(tag(quest("BALL")), "play");
    }
}
