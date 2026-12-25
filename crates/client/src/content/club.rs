use ui::layout::Layout;

type Parse<'a> = &'a dyn Fn(&str) -> Result<Layout, String>;

pub struct Sources<'a> {
    pub catalog: Parse<'a>,
    pub toolbar: Parse<'a>,
    pub notifications: Parse<'a>,
    pub room_ui: Parse<'a>,
}

pub struct ClubLayouts {
    pub center: Layout,
    pub breakdown: Layout,
    pub benefits: Layout,
    pub extension: Layout,
    pub discount: Layout,
    pub citizenship: Layout,
    pub quests: Layout,
    pub gift: Layout,
    pub required: Layout,
}

impl ClubLayouts {
    pub fn load(sources: &Sources) -> Result<Self, String> {
        let Sources { catalog, toolbar, notifications, room_ui } = sources;
        Ok(Self {
            center: catalog("club_center_xml")?,
            breakdown: catalog("club_center_special_info_xml")?,
            benefits: catalog("vip_benefits")?,
            extension: catalog("club_extend_confirmation")?,
            discount: toolbar("club_discount_promotion_xml")?,
            citizenship: toolbar("vip_discount_promotion_v2_xml")?,
            quests: toolbar("vip_quests_promo_xml")?,
            gift: notifications("club_gift_notification_xml")?,
            required: room_ui("viprequired_xml")?,
        })
    }
}

pub struct ClubPageLayouts {
    pub basic_item: Layout,
    pub vip_item: Layout,
    pub info_item: Layout,
    pub offer_item: Layout,
    pub confirmation: Layout,
    pub gift_item: Layout,
    pub gift_confirmation: Layout,
}

impl ClubPageLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            basic_item: parse("club_buy_hc_item")?,
            vip_item: parse("club_buy_vip_item")?,
            info_item: parse("club_buy_info_item")?,
            offer_item: parse("vip_buy_item")?,
            confirmation: parse("club_buy_confirmation")?,
            gift_item: parse("club_gift_list_item")?,
            gift_confirmation: parse("club_gift_confirmation")?,
        })
    }
}
