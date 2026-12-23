#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarAddition {
    pub id: u32,
    pub image: String,
    pub tip: String,
    pub count: u32,
    pub is_active: bool,
}

#[derive(Debug, Default)]
pub struct ToolbarAdditions {
    icons: Vec<ToolbarAddition>,
    revision: u32,
}

impl ToolbarAdditions {
    pub fn set(&mut self, icons: Vec<ToolbarAddition>) {
        if self.icons != icons {
            self.icons = icons;
            self.revision += 1;
        }
    }

    pub fn icons(&self) -> &[ToolbarAddition] {
        &self.icons
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}
