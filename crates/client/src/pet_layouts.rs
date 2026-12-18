use ui::layout::Layout;

pub const OBJECT_LIBRARY: &str = "room-object-visualization-lib";

pub struct PetLayouts {
    pub menu: Layout,
    pub own_menu: Layout,
    pub view: Layout,
    pub commands: Layout,
    pub bot_view: Layout,
    pub rentable_bot_view: Layout,
}

impl PetLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("pet_menu")?,
            own_menu: parse("own_pet_menu")?,
            view: parse("pet_view")?,
            commands: parse("pet_commands")?,
            bot_view: parse("bot_view")?,
            rentable_bot_view: parse("rentable_bot_view")?,
        })
    }
}
