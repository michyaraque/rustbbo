use ui::layout::Layout;

pub const OBJECT_LIBRARY: &str = "room-object-visualization-lib";

pub struct PetLayouts {
    pub menu: Layout,
    pub own_menu: Layout,
    pub view: Layout,
    pub commands: Layout,
    pub bot_view: Layout,
    pub rentable_bot_view: Layout,
    pub rarity: Layout,
    pub holiday: Layout,
    pub products: PetProductLayouts,
    pub breeding: PetBreedingLayouts,
    pub bot_skills: BotSkillLayouts,
}

pub struct PetProductLayouts {
    pub menu: Layout,
    pub frame: Layout,
    pub revive_frame: Layout,
    pub rebreed_frame: Layout,
    pub fertilize_frame: Layout,
    pub shampoo: Layout,
    pub custom_part: Layout,
    pub custom_part_shampoo: Layout,
    pub saddle: Layout,
    pub revive: Layout,
    pub rebreed: Layout,
    pub fertilize: Layout,
    pub seed_menu: Layout,
    pub seed: Layout,
}

pub struct PetBreedingLayouts {
    pub menu: Layout,
    pub plants: Layout,
    pub result: Layout,
    pub nest: Layout,
    pub nest_success: Layout,
    pub breed: Layout,
}

pub struct BotSkillLayouts {
    pub name: Layout,
    pub chatter: Layout,
}

impl PetProductLayouts {
    fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("use_product_menu")?,
            frame: parse("use_product_widget_frame_xml")?,
            revive_frame: parse("use_product_widget_frame_monsterplant_xml")?,
            rebreed_frame: parse("use_product_widget_frame_monsterplant_rebreed_xml")?,
            fertilize_frame: parse("use_product_widget_frame_monsterplant_fertilize_xml")?,
            shampoo: parse("use_product_controller_shampoo_xml")?,
            custom_part: parse("use_product_controller_custom_part_xml")?,
            custom_part_shampoo: parse("use_product_controller_custom_part_shampoo_xml")?,
            saddle: parse("use_product_controller_saddle_xml")?,
            revive: parse("use_product_controller_revive_monsterplant_xml")?,
            rebreed: parse("use_product_controller_rebreed_monsterplant_xml")?,
            fertilize: parse("use_product_controller_fertilize_monsterplant_xml")?,
            seed_menu: parse("monsterplant_seed_menu")?,
            seed: parse("use_product_controller_plant_seed_xml")?,
        })
    }
}

impl PetBreedingLayouts {
    fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            menu: parse("breed_pet_menu")?,
            plants: parse("breed_pets_confirmation_xml")?,
            result: parse("breed_pets_result_xml")?,
            nest: parse("confirm_pet_breeding_xml")?,
            nest_success: parse("nestBreedingSuccess_xml")?,
            breed: parse("pet_breeding_pet_preview_xml")?,
        })
    }
}

impl PetLayouts {
    pub fn load(
        parse: impl Fn(&str) -> Result<Layout, String>,
        windows: impl Fn(&str) -> Result<Layout, String>,
        inventory: impl Fn(&str) -> Result<Layout, String>,
    ) -> Result<Self, String> {
        Ok(Self {
            menu: parse("pet_menu")?,
            own_menu: parse("own_pet_menu")?,
            view: parse("pet_view")?,
            commands: parse("pet_commands")?,
            bot_view: parse("bot_view")?,
            rentable_bot_view: parse("rentable_bot_view")?,
            rarity: windows("rarity_item_overlay_preview_xml")?,
            holiday: inventory("pet_holiday_confirm_xml")?,
            products: PetProductLayouts::load(&parse)?,
            breeding: PetBreedingLayouts::load(&parse)?,
            bot_skills: BotSkillLayouts { name: parse("name_configuration_xml")?, chatter: parse("chatter_configuration_xml")? },
        })
    }
}
