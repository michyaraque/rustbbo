use ui::layout::Layout;

pub struct DimmerLayouts {
    pub window: Layout,
    pub color_cell: Layout,
}

pub struct MannequinLayouts {
    pub frame: Layout,
    pub controller_main: Layout,
    pub controller_save: Layout,
    pub peer_main: Layout,
    pub no_club: Layout,
    pub wrong_gender: Layout,
}

pub struct TrophyLayouts {
    pub card: Layout,
    pub niko: Layout,
    pub mystery: Layout,
}

pub struct RequirementLayouts {
    pub costume: Layout,
    pub respect: Layout,
}

pub struct FurniDialogLayouts {
    pub dimmer: DimmerLayouts,
    pub background_color: Layout,
    pub stack_height: Layout,
    pub mannequin: MannequinLayouts,
    pub trophy: TrophyLayouts,
    pub recolor: Layout,
    pub requirements: RequirementLayouts,
}

impl FurniDialogLayouts {
    pub fn load(parse: impl Fn(&str) -> Result<Layout, String>) -> Result<Self, String> {
        Ok(Self {
            dimmer: DimmerLayouts { window: parse("dimmer_ui")?, color_cell: parse("dimmer_color_chooser_cell")? },
            background_color: parse("background_color_ui_xml")?,
            stack_height: parse("custom_stack_height_xml")?,
            mannequin: MannequinLayouts {
                frame: parse("mannequin_widget_frame_xml")?,
                controller_main: parse("mannequin_controller_main_xml")?,
                controller_save: parse("mannequin_controller_save_xml")?,
                peer_main: parse("mannequin_peer_main_xml")?,
                no_club: parse("mannequin_no_club_xml")?,
                wrong_gender: parse("mannequin_wrong_gender_xml")?,
            },
            trophy: TrophyLayouts { card: parse("trophy")?, niko: parse("niko_trophy")?, mystery: parse("mysterytrophy_xml")? },
            recolor: parse("furniture_recolor_xml")?,
            requirements: RequirementLayouts {
                costume: parse("costumehopper_costumerequired_xml")?,
                respect: parse("respect_giving_failed_notification_xml")?,
            },
        })
    }
}
