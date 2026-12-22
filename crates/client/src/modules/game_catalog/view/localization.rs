use ui::layout::Node;

pub const HEADER_IMAGE: &str = "catalog.header.image";
pub const HEADER_DESCRIPTION: &str = "catalog.header.description";

const DEFAULT_TEXTS: &[&str] = &[HEADER_DESCRIPTION, "ctlg_description", "ctlg_special_txt", "ctlg_text_1", "ctlg_text_2"];
const DEFAULT_IMAGES: &[&str] = &[HEADER_IMAGE, "ctlg_teaserimg_1", "ctlg_special_img", "ctlg_teaserimg_2", "ctlg_teaserimg_3"];
const PETS_TEXTS: &[&str] = &[HEADER_DESCRIPTION, "ctlg_text_1", "ctlg_text_2", "ctlg_text_3"];
const DESCRIPTION_ONLY: &[&str] = &["ctlg_description"];

fn text_fields(code: &str) -> &'static [&'static str] {
    match code {
        "camera1" => &[HEADER_DESCRIPTION, "ctlg_text_1"],
        "presents" => &[HEADER_DESCRIPTION, "ctlg_text1"],
        "pets" | "pets2" | "pets3" => PETS_TEXTS,
        "info_rentables" => &[HEADER_DESCRIPTION, "ctlg_text_1", "ctlg_text_2", "ctlg_text_3", "ctlg_text_4", "ctlg_text_5"],
        "info_duckets" | "info_loyalty" | "builders_club_frontpage" | "builders_club_addons" | "builders_club_loyalty" => DESCRIPTION_ONLY,
        "trophies" => &["trophy.description", "trophy.enscription"],
        "frontpage4" => &["ctlg_txt1", "ctlg_txt2"],
        _ => DEFAULT_TEXTS,
    }
}

pub fn page_fields(code: &str) -> impl Iterator<Item = &'static str> {
    text_fields(code).iter().copied().filter(|&name| name != HEADER_DESCRIPTION)
}

fn image_fields(code: &str) -> &'static [&'static str] {
    match code {
        "frontpage4" => &[HEADER_IMAGE, "ctlg_teaserimg_1"],
        _ => DEFAULT_IMAGES,
    }
}

pub fn text_field(code: &str, index: usize) -> Option<&'static str> {
    text_fields(code).get(index).copied()
}

pub fn image_field(code: &str, index: usize) -> Option<&'static str> {
    image_fields(code).get(index).copied()
}

pub fn localize_page(page: &mut Node, code: &str, texts: &[String], images: &[String], image_url: impl Fn(&str) -> String) {
    for (i, text) in texts.iter().enumerate() {
        let Some(name) = text_field(code, i).filter(|&n| n != HEADER_DESCRIPTION) else { continue };
        if let Some(n) = page.find_mut(name) {
            n.caption = text.replace("\r\n", "\n");
        }
    }
    for (i, image) in images.iter().enumerate() {
        let Some(name) = image_field(code, i).filter(|&n| n != HEADER_IMAGE && !image.is_empty()) else { continue };
        if let Some(n) = page.find_mut(name) {
            n.vars.insert("asset_uri".into(), image_url(image).into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_follow_the_layout() {
        assert_eq!(text_field("default_3x3", 0), Some(HEADER_DESCRIPTION));
        assert_eq!(text_field("default_3x3", 1), Some("ctlg_description"));
        assert_eq!(text_field("info_duckets", 0), Some("ctlg_description"));
        assert_eq!(text_field("pets2", 3), Some("ctlg_text_3"));
        assert_eq!(text_field("trophies", 2), None);
        assert_eq!(image_field("single_bundle", 2), Some("ctlg_special_img"));
        assert_eq!(image_field("frontpage4", 2), None);
    }
}
