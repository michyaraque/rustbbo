use ui::layout::Layout;

pub struct SettingsLayouts {
    pub menu: Layout,
    pub category: Layout,
    pub sound: Layout,
    pub chat: Layout,
    pub other: Layout,
}

impl SettingsLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("settings_xml")?,
            category: parse("setting_category_xml")?,
            sound: parse("me_menu_sound_settings_xml")?,
            chat: parse("toolbar_chat_settings_xml")?,
            other: parse("me_menu_other_settings_xml")?,
        })
    }
}
