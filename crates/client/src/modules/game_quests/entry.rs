use proto::messages::QuestData;
use ui::layout::Node;

use super::locale::Locale;
use super::nodes::{self, asset, caption, color, show, text_color};
use crate::content::QuestLayouts;

const COL_SPACING: i32 = 5;
const CANCEL_LINK_OFFSET_FROM_RIGHT: i32 = 10;
const COMPLETION_TEXT_OFFSET_FROM_BOTTOM: i32 = 30;
const REWARD_ROW: [&str; 3] = ["reward_caption_txt", "reward_amount_txt", "currency_icon"];
const REWARD_SPACING: i32 = 3;
const SINGLE_LINE_HEADER: i32 = 17;
const HEADER_Y_SINGLE: i32 = 12;
const HEADER_Y_DOUBLE: i32 = 2;
const HOURGLASS: &str = "icon_hourglass_png";

pub const CAMPAIGN: &str = "campaign_container";
pub const QUEST: &str = "quest_container";
pub const ACCEPT: &str = "accept_button";
pub const CANCEL: &str = "cancel_region";
pub const HINT: &str = "hint_txt";
pub const LINK: &str = "link_region";

pub fn build(layouts: &QuestLayouts, locale: &Locale) -> Node {
    let mut entry = layouts.entry.root.clone();
    let campaign = layouts.campaign.root.clone();
    let mut quest = layouts.quest.root.clone();
    let mut completed = layouts.campaign_completed.root.clone();
    let arrows = layouts.arrows.root.clone();
    quest.rect.x = campaign.rect.x + campaign.rect.w + COL_SPACING;
    completed.rect.x = quest.rect.x;
    entry.rect.w = quest.rect.x + quest.rect.w;
    entry.children.extend([campaign, quest, completed, arrows]);
    show(&mut entry, HINT, false);
    show(&mut entry, LINK, false);
    nodes::prepare(&mut entry, locale);
    set_height(&mut entry);
    entry
}

pub fn set_height(entry: &mut Node) {
    let Some(height) = nodes::rect(entry, QUEST).map(|r| r.h) else { return };
    let Some(campaign) = entry.find_mut(CAMPAIGN) else { return };
    let width = campaign.rect.w;
    campaign.resize(width, height);
    let (campaign_x, campaign_w) = (campaign.rect.x, campaign.rect.w);
    if let Some(text) = campaign.find_mut("completion_txt") {
        text.rect.y = height - COMPLETION_TEXT_OFFSET_FROM_BOTTOM;
    }
    if let Some(bottom) = campaign.find_mut("bg_bottom") {
        bottom.rect.h = (height - 4) / 2;
        bottom.rect.y = 2 + bottom.rect.h;
    }
    entry.rect.h = height;
    if let Some(arrows) = entry.find_mut("entry_arrows_cont") {
        arrows.rect.x = campaign_x + campaign_w - 2;
        arrows.rect.y = (height - arrows.rect.h).div_euclid(2) + 1;
    }
}

pub fn refresh(entry: &mut Node, q: &QuestData, locale: &Locale, seconds_left: i64) {
    caption(entry, "campaign_header_txt", &locale.campaign_name(q));
    caption(entry, "completion_txt", &format!("{}/{}", q.completed_quests_in_campaign, q.quest_count_in_campaign));
    show(entry, "campaign_pic_bitmap", true);
    asset(entry, "campaign_pic_bitmap", &locale.campaign_image(q));
    let pick = |on: u32, off: u32| if q.accepted { on } else { off };
    color(entry, "bg", pick(0xFFC29D3B, 0xFF646464));
    color(entry, "bg_top", pick(0xFFFFD788, 0xFFBABABA));
    color(entry, "bg_bottom", pick(0xFFFFC758, 0xFFABABAB));
    let done = q.completed_campaign();
    show(entry, "completion_bg_red_bitmap", !done && q.completed_quests_in_campaign < 1);
    show(entry, "completion_bg_blue_bitmap", !done && q.completed_quests_in_campaign > 0);
    show(entry, "completion_bg_green_bitmap", done);
    show(entry, "arrow_0", !q.accepted);
    show(entry, "arrow_1", q.accepted);
    show(entry, QUEST, !done);
    show(entry, "campaign_completed_container", done);
    if !done && let Some(quest) = entry.find_mut(QUEST) {
        refresh_quest(quest, q, locale, seconds_left);
    }
}

fn refresh_quest(e: &mut Node, q: &QuestData, locale: &Locale, seconds_left: i64) {
    caption(e, "quest_header_txt", &locale.quest_name(q));
    caption(e, "desc_txt", &locale.quest_desc(q));
    show(e, "timeleft_txt", q.seasonal);
    if q.seasonal {
        caption(e, "timeleft_txt", &locale.friendly_time(seconds_left, ".short"));
        asset(e, "hourglass_icon", HOURGLASS);
    }
    show(e, "hourglass_icon", q.seasonal);
    show(e, "cancel_txt", q.accepted);
    show(e, CANCEL, q.accepted);
    show(e, ACCEPT, !q.accepted);
    nodes::paint(e, if q.accepted { 0xF3DEB8 } else { 0xC8C8C8 });
    color(e, "quest_header", if q.accepted { 0xEDB23A } else { 0x8D8D8D });
    let header = if q.accepted { 0xFFFFFFFF } else { 0xFF373737 };
    text_color(e, "quest_header_txt", header);
    text_color(e, "timeleft_txt", header);
    asset(e, "quest_pic_bitmap", &locale.quest_image(q));
    let reward = q.activity_point_type >= 0 && q.reward_currency_amount >= 1;
    for name in REWARD_ROW {
        show(e, name, reward);
    }
    if reward {
        caption(e, "reward_amount_txt", &q.reward_currency_amount.to_string());
        if let Some(icon) = e.find_mut("currency_icon") {
            icon.style = locale.currency_icon_style(q.activity_point_type, true);
        }
    }
    show(e, "delay_desc_txt", false);
    show(e, "delay_txt", false);
    show(e, "desc_txt", true);
}

pub fn arrange(entry: &mut Node) {
    if let Some(header) = entry.find_mut("campaign_header_txt") {
        header.rect.y = if header.rect.h <= SINGLE_LINE_HEADER { HEADER_Y_SINGLE } else { HEADER_Y_DOUBLE };
    }
    let Some(quest) = entry.find_mut(QUEST) else { return };
    let quest_width = quest.rect.w;
    let cancel_width = nodes::rect(quest, "cancel_txt").map(|r| r.w);
    if let (Some(width), Some(region)) = (cancel_width, quest.find_mut(CANCEL)) {
        region.rect.w = width;
        region.rect.x = quest_width - width - CANCEL_LINK_OFFSET_FROM_RIGHT;
    }
    if nodes::visible(quest, REWARD_ROW[0]) {
        let mut x = nodes::rect(quest, REWARD_ROW[0]).map_or(0, |r| r.x);
        for name in REWARD_ROW {
            if let Some(n) = quest.find_mut(name).filter(|n| n.visible) {
                n.rect.x = x;
                x += n.rect.w + REWARD_SPACING;
            }
        }
    }
}
