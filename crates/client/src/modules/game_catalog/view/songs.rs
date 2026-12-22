use super::CatalogView;

pub const SONG_WIDGET: &str = "songDiskProductViewWidget";
pub const LISTEN: &str = "listen";
const PLAY_CONTAINER: &str = "playPreviewContainer";
const LENGTH: &str = "ctlg_song_length";
const NAME: &str = "ctlg_product_name";
const DESCRIPTION: &str = "ctlg_description";

impl CatalogView {
    pub fn prepare_songs(&mut self) {
        self.window.show(PLAY_CONTAINER, false);
        self.window.enable(LISTEN, false);
    }

    pub fn offer_song(&mut self) {
        self.window.show(PLAY_CONTAINER, true);
    }

    pub fn show_song(&mut self, length: Option<String>) {
        self.window.enable(LISTEN, length.is_some());
        self.window.caption(LENGTH, length.unwrap_or_default());
    }

    pub fn place_song_description(&mut self) {
        self.window.amend(&[SONG_WIDGET], |widget| {
            let Some(bottom) = widget.find(NAME).map(|name| name.rect.y + name.rect.h) else { return };
            if let Some(description) = widget.find_mut(DESCRIPTION) {
                description.rect.y = bottom;
            }
        });
    }
}
