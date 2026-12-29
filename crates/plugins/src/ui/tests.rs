use super::*;
use crate::prelude::Sound;

fn touch(id: u32, change: Change) -> Option<Touch> {
    Some(Touch { id, change })
}

#[test]
fn a_number_stays_between_its_limits_and_says_its_decimals() {
    let (mut memory, mut height, mut column) = (Memory::default(), 1.5f32, 3i32);
    let mut draw = |touch| {
        Ui::draw(&mut memory, touch, |ui| {
            ui.number("Height", &mut height, 0.0..=80.0);
            ui.number("X", &mut column, 0..=11);
        })
    };
    draw(touch(0, Change::Number(2.25)));
    let shown = draw(touch(1, Change::Number(40.0)));
    assert!(matches!(shown[0].kind, Kind::Number { value: 2.25, decimals: 2, .. }));
    assert!(matches!(shown[1].kind, Kind::Number { value: 11.0, decimals: 0, .. }));
}

#[test]
fn a_widget_changes_the_value_it_was_given() {
    let (mut is_on, mut name, mut light, mut memory) = (false, String::new(), 80u8, Memory::default());
    let mut draw = |touch| {
        Ui::draw(&mut memory, touch, |ui| {
            ui.toggle("On", &mut is_on);
            ui.input("Name", &mut name).placeholder("Pip").longest(12);
            ui.slider("Light", &mut light, 10..=200);
            if ui.button("Reset").clicked() {
                light = 80;
            }
        })
    };
    draw(touch(0, Change::Clicked));
    draw(touch(1, Change::Text("Pip".into())));
    let shown = draw(touch(2, Change::Number(900.0)));
    assert!(matches!(shown[0].kind, Kind::Toggle { is_on: true, .. }));
    assert!(matches!(&shown[1].kind, Kind::Input { value, longest: 12, .. } if value == "Pip"));
    assert!(matches!(shown[2].kind, Kind::Slider { value: 200.0, .. }));
    draw(touch(3, Change::Clicked));
    assert_eq!((is_on, name.as_str(), light), (true, "Pip", 80));
}

#[test]
fn a_list_can_start_at_the_bottom_with_the_same_rows() {
    let shown = Ui::draw(&mut Memory::default(), None, |ui| {
        ui.list(120, |ui| {
            ui.text("first");
        });
        ui.list(80, |ui| {
            ui.text("older");
            ui.text("newer");
        })
        .from_bottom();
    });
    assert!(matches!(&shown[0].kind, Kind::List { height: 120, rows } if rows.len() == 1));
    assert!(matches!(&shown[1].kind, Kind::ListFromBottom { height: 80, rows } if rows.len() == 2));
}

#[test]
fn a_face_and_a_leaning_text_keep_what_they_show() {
    let look = crate::looks::Look { figure: "hd-180-1".to_owned(), ..Default::default() };
    let shown = Ui::draw(&mut Memory::default(), None, |ui| {
        ui.avatar(&look).face();
        ui.text("psst").italic().bold();
    });
    assert!(matches!(&shown[0].kind, Kind::Face { figure } if figure == "hd-180-1"));
    assert!(matches!(&shown[1].kind, Kind::ItalicText { text, look } if text == "psst" && look.is_bold));
}

#[test]
fn only_the_open_tab_is_drawn_and_it_stays_open() {
    let mut memory = Memory::default();
    let mut drawn = Vec::new();
    for picked in [None, touch(0, Change::Picked(1)), None] {
        Ui::draw(&mut memory, picked, |ui| {
            ui.tab("One", |_| drawn.push(1));
            ui.tab("Two", |_| drawn.push(2));
        });
    }
    assert_eq!(drawn, [1, 2, 2]);
}

#[test]
fn a_tab_has_the_picture_and_the_text_said_after_it() {
    let shown = Ui::draw(&mut Memory::default(), None, |ui| {
        ui.tab("One", |ui| _ = ui.text("1"));
        ui.tab("Two", |ui| _ = ui.text("2")).icon(Image::own("two.png")).tip("The second");
        ui.tab("Three", |_| ());
    });
    let [Widget { kind: Kind::Tabs { heads, chosen: 0, .. }, .. }] = &shown[..] else { panic!("no tabs") };
    let said: Vec<_> = heads.iter().map(|head| (head.title.as_str(), head.icon.as_ref().map(Image::file), head.tip.as_str())).collect();
    assert_eq!(said, [("One", None, ""), ("Two", Some("two.png"), "The second"), ("Three", None, "")]);
}

#[test]
fn a_tab_can_be_opened_by_its_title() {
    let mut memory = Memory::default();
    let mut open = |wanted: Option<&str>| {
        let shown = Ui::draw(&mut memory, None, |ui| {
            wanted.into_iter().for_each(|title| ui.open_tab(title));
            ["One", "Two", "Three"].into_iter().for_each(|title| _ = ui.tab(title, |ui| _ = ui.text(title)));
        });
        let Kind::Tabs { chosen, body, .. } = &shown[0].kind else { panic!("no tabs") };
        (*chosen, body.clone())
    };
    let (two, still, gone) = (open(Some("Two")), open(None), open(Some("Four")));
    assert!(matches!(&two.1[..], [Widget { kind: Kind::Text { text, .. }, .. }] if text == "Two"));
    assert_eq!((two.0, still.0, gone.0), (1, 1, 1));
}

#[test]
fn what_is_off_does_not_answer() {
    let (mut value, mut memory) = (false, Memory::default());
    let shown = Ui::draw(&mut memory, touch(0, Change::Clicked), |ui| {
        ui.enabled(false, |ui| {
            ui.toggle("On", &mut value);
        });
        ui.separator();
    });
    assert_eq!((value, shown[0].is_enabled, shown[1].is_enabled), (false, false, true));
}

#[test]
fn the_things_of_a_list_keep_their_number_when_others_leave() {
    let mut memory = Memory::default();
    let mut ids = |names: &[&str]| -> Vec<u32> {
        let shown = Ui::draw(&mut memory, None, |ui| {
            for name in names {
                ui.id(name, |ui| _ = ui.button(*name).clicked());
            }
        });
        shown.iter().map(|widget| widget.id).collect()
    };
    let (all, fewer) = (ids(&["Pip", "Lou", "Max"]), ids(&["Lou", "Max"]));
    assert_eq!(all[1..], fewer);
    assert_ne!(all[0], all[1]);
}

#[test]
fn an_enum_of_the_client_can_be_picked() {
    let (mut sound, mut memory) = (Sound::CameraShutter, Memory::default());
    let shown = Ui::draw(&mut memory, touch(0, Change::Picked(1)), |ui| _ = ui.choice("Sound", &mut sound).changed());
    assert_eq!(sound, Sound::CuckooClock);
    assert!(matches!(&shown[0].kind, Kind::Choice { options, chosen: Some(1), .. } if options[1] == "Cuckoo clock"));
}

#[test]
fn one_of_some_things_or_none_is_picked_by_its_name() {
    let things = ["Bell".to_owned(), "Lamp".to_owned()];
    let mut value = Some("Lamp".to_owned());
    let mut draw = |touch| {
        let mut memory = Memory::default();
        let widgets = Ui::draw(&mut memory, touch, |ui| {
            ui.pick("Thing", &mut value, &things).none("As usual");
        });
        let Kind::Choice { options, chosen, .. } = &widgets[0].kind else { panic!("it is a menu") };
        assert_eq!(options, &["As usual", "Bell", "Lamp"]);
        (*chosen, value.clone())
    };
    assert_eq!(draw(None), (Some(2), Some("Lamp".into())));
    assert_eq!(draw(touch(0, Change::Picked(1))), (Some(1), Some("Bell".into())));
    assert_eq!(draw(touch(0, Change::Picked(0))), (Some(0), None));
}

#[test]
fn a_right_click_is_told_where_it_is_asked() {
    let mut memory = Memory::default();
    let mut draw = |touch| {
        let mut is_clicked = false;
        let shown = Ui::draw(&mut memory, touch, |ui| {
            ui.group("Page", |ui| _ = ui.text("One"));
            is_clicked = ui.right_clicked();
        });
        (shown, is_clicked)
    };
    let (shown, is_clicked) = draw(None);
    assert!(matches!(shown[1].kind, Kind::RightClick) && !is_clicked);
    assert!(draw(touch(shown[1].id, Change::Clicked)).1);
}

#[test]
fn a_popup_closes_when_it_is_left_and_the_rest_keep_their_place() {
    let (mut memory, mut is_open, mut clicks) = (Memory::default(), true, 0);
    let mut draw = |touch| {
        let shown = Ui::draw(&mut memory, touch, |ui| {
            ui.slot(1);
            ui.popup(&mut is_open, |ui| clicks += i32::from(ui.button("Turn").clicked()));
            ui.text("Below");
        });
        (shown, is_open, clicks)
    };
    let (shown, ..) = draw(None);
    let [slot, popup, below] = &shown[..] else { panic!("{shown:?}") };
    let Kind::Popup(inside) = &popup.kind else { panic!("{popup:?}") };
    assert_eq!((slot.id, below.id), (0, 2));
    let (_, is_open, clicks) = draw(touch(inside[0].id, Change::Clicked));
    assert_eq!((is_open, clicks), (true, 1));
    let (shown, is_open, _) = draw(touch(popup.id, Change::Clicked));
    assert!(!is_open && shown.len() == 2 && shown[1].id == below.id);
}

#[test]
fn a_fade_is_told_only_when_its_value_is_another_one() {
    let fade = |page: &str| Ui::draw(&mut Memory::default(), None, |ui| ui.fade_on_change(page)).remove(0).kind;
    assert!(matches!(fade("songs"), Kind::Fade(_)));
    assert_eq!(fade("songs"), fade("songs"));
    assert_ne!(fade("songs"), fade("friends"));
}
