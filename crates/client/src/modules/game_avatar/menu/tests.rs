use ui::layout::Node;
use ui::skin::Rect;
use ui::window::Window;

use super::pet;
use super::pet_menu::PetMenu;
use super::{AvatarMenu, Kind};
use crate::engine::Engine;
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Me, Settings, ToolbarIcon};
use crate::modules::game_avatar::tests::standing_unit;
use framework::Module;
use proto::messages::UnitKind;

mod hover {
    use super::*;
    use crate::engine::pick::{Hit, HitMasks, Substance};
    use crate::modules::game_room::clicked_at;
    use render::TexRect;
    use room::furni::SpriteTag;

    const USER: Target = Target::Unit(7);
    const DOOR: Target = Target::Furni(501);

    fn scene(layers: &[(Target, [u8; 3])]) -> Engine {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut masks = HitMasks::new(16);
        for (i, &(target, alpha)) in layers.iter().enumerate() {
            let tex = TexRect { page: 0, x: 0, y: i as u16, w: 3, h: 1 };
            masks.mark(tex, alpha.map(|a| [0, 0, 0, a]).as_flattened());
            let hit =
                Hit { target, x: 0.0, y: 0.0, size: [3.0, 1.0], tex, mirrored: false, tag: SpriteTag::Plain, substance: Substance::Solid };
            engine.state.hits.push(i as f64, hit);
        }
        engine.state.assets.masks = Some(masks);
        engine
    }

    fn hover(engine: &mut Engine, menu: &mut AvatarMenu, x: f32) -> Option<i32> {
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" };
        menu.event(&mut ctx, &Event::Hover { x, y: 0.0 });
        menu.hovered
    }

    #[test]
    fn crossing_a_user_behind_a_door_shows_the_name_but_clicks_the_door() {
        let mut engine = scene(&[(DOOR, [255; 3]), (USER, [0, 255, 0])]);
        let mut menu = AvatarMenu::default();
        assert_eq!([0.0, 1.0, 2.0].map(|x| hover(&mut engine, &mut menu, x)), [None, Some(7), None]);
        assert_eq!(clicked_at(&engine.state, 1.0, 0.0).unwrap().target, DOOR);
    }

    #[test]
    fn the_nearest_user_has_the_name_and_leaving_them_shows_the_one_behind() {
        let mut engine = scene(&[(USER, [255, 255, 0]), (Target::Unit(8), [255; 3])]);
        let mut menu = AvatarMenu::default();
        assert_eq!([0.0, 1.0, 2.0, 1.0].map(|x| hover(&mut engine, &mut menu, x)), [Some(7), Some(7), Some(8), Some(7)]);
    }

    #[test]
    fn entering_a_furni_in_front_or_behind_keeps_the_name() {
        for item in [Target::WallItem(21), DOOR] {
            for layers in [[(item, [0, 255, 255]), (USER, [255, 255, 0])], [(USER, [255, 255, 0]), (item, [0, 255, 255])]] {
                let mut engine = scene(&layers);
                let mut menu = AvatarMenu::default();
                assert_eq!([0.0, 1.0, 2.0, 1.0].map(|x| hover(&mut engine, &mut menu, x)), [Some(7), Some(7), None, Some(7)]);
            }
        }
    }

    #[test]
    fn crossing_two_sprites_of_the_same_door_keeps_the_name() {
        let mut engine = scene(&[(DOOR, [255; 3]), (USER, [255; 3])]);
        let door = *engine.state.hits.first(|hit| hit.target == DOOR).unwrap();
        engine.state.hits.push(-1.0, Hit { x: 1.0, tag: SpriteTag::TurnOn, ..door });
        let mut menu = AvatarMenu::default();
        assert_eq!([0.0, 1.0].map(|x| hover(&mut engine, &mut menu, x)), [Some(7); 2]);
    }

    #[test]
    fn a_furni_with_the_number_of_a_user_does_not_take_their_name() {
        let mut engine = scene(&[(Target::Furni(7), [255; 3]), (USER, [255, 0, 0])]);
        let mut menu = AvatarMenu::default();
        assert_eq!([0.0, 1.0, 2.0].map(|x| hover(&mut engine, &mut menu, x)), [Some(7), None, None]);
    }

    #[test]
    fn the_name_goes_when_the_user_walks_away_or_the_pointer_leaves_the_window() {
        let mut engine = scene(&[(USER, [255, 0, 255])]);
        let mut menu = AvatarMenu::default();
        let bus = |engine: &mut Engine, act: &mut dyn FnMut(&mut Ctx)| {
            act(&mut Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" });
        };
        assert_eq!(hover(&mut engine, &mut menu, 0.0), Some(7));
        engine.state.ui.mouse = (1, 0);
        bus(&mut engine, &mut |ctx| menu.update(ctx, 0.0));
        assert_eq!(menu.hovered, Some(7), "a gap of the picture is still the user");
        engine.state.ui.mouse = (9, 0);
        bus(&mut engine, &mut |ctx| menu.update(ctx, 0.0));
        assert_eq!(menu.hovered, None);
        assert_eq!(hover(&mut engine, &mut menu, 0.0), Some(7));
        bus(&mut engine, &mut |ctx| menu.event(ctx, &Event::PointerLeft));
        assert_eq!(menu.hovered, None);
    }

    #[test]
    fn clicking_through_a_user_keeps_their_hover_name() {
        let mut engine = scene(&[(USER, [255; 3])]);
        let mut user = standing_unit();
        user.info.kind = UnitKind::User;
        engine.state.units.map.insert(7, user);
        engine.state.options.click_through_avatars = true;
        assert_eq!(hover(&mut engine, &mut AvatarMenu::default(), 0.0), Some(7));
        assert!(clicked_at(&engine.state, 0.0, 0.0).is_none());
    }

    #[test]
    fn a_new_room_can_hover_the_same_player_index_at_double_zoom() {
        let mut engine = scene(&[(DOOR, [255; 3]), (USER, [0, 255, 0])]);
        engine.state.screen.set_room_scale(2.0);
        let mut menu = AvatarMenu::default();
        for event in [Event::RoomLeft, Event::RoomEntered { room_id: 4 }] {
            assert_eq!(hover(&mut engine, &mut menu, 2.0), Some(7));
            menu.event(&mut Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" }, &event);
            assert_eq!(menu.hovered, None);
        }
        assert_eq!(hover(&mut engine, &mut menu, 2.0), Some(7));
    }

    #[test]
    fn wired_and_drag_only_hits_cannot_reveal_a_name() {
        use crate::wired::clicks::Permission;
        use proto::messages::{CLICK_USER_PASS_THROUGH, WiredClickSettings};

        let mut engine = scene(&[(USER, [255; 3])]);
        let mut menu = AvatarMenu::default();
        let settings = WiredClickSettings { user_option: CLICK_USER_PASS_THROUGH, ..Default::default() };
        engine.state.wired_clicks.receive(settings, Permission::None, 0.0);
        assert_eq!(hover(&mut engine, &mut menu, 0.0), None);
        engine.state.wired_clicks.ignore(true);
        assert_eq!(hover(&mut engine, &mut menu, 0.0), Some(7));
        let body = *engine.state.hits.first(|_| true).unwrap();
        engine.state.hits.clear();
        engine.state.hits.push_only_dragged(1.0, body);
        assert_eq!(hover(&mut engine, &mut menu, 0.0), None);
    }
}

#[test]
fn the_menu_of_a_user_closes_when_the_room_is_left() {
    for event in [Event::RoomLeft, Event::RoomEntered { room_id: 4 }] {
        let mut engine = Engine::new(Settings::default(), |_| {});
        engine.state.selected = Some(Target::Unit(7));
        let mut menu = AvatarMenu { window: Some(Window::new(Node::default())), unit: Some(7), hovered: Some(7), ..AvatarMenu::default() };
        menu.event(&mut Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" }, &event);
        assert!(menu.window.is_none() && menu.unit.is_none() && menu.hovered.is_none());
        assert_eq!(engine.state.selected, None);
    }
}

#[test]
fn a_second_click_on_a_user_closes_the_menu_and_keeps_the_user_selected() {
    for (kind, is_closed) in [(Kind::Own, true), (Kind::User, true), (Kind::RentableBot, false), (Kind::Pet, false)] {
        let mut engine = Engine::new(Settings::default(), |_| {});
        engine.state.selected = Some(Target::Unit(7));
        let mut menu = AvatarMenu { window: Some(Window::new(Node::default())), unit: Some(7), kind, ..AvatarMenu::default() };
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" };
        menu.event(&mut ctx, &Event::Selected(Some(Target::Unit(8))));
        assert!(menu.window.is_some(), "another one was clicked: {kind:?}");
        menu.event(&mut ctx, &Event::Selected(Some(Target::Unit(7))));
        assert_eq!((menu.window.is_none(), menu.unit.is_none()), (is_closed, is_closed), "{kind:?}");
        assert_eq!(ctx.state.selected, Some(Target::Unit(7)));
    }
}

#[test]
fn menu_actions_leave_the_unit_selected_until_the_room_is_clicked() {
    for (kind, item) in [
        (Kind::User, "whisper"),
        (Kind::User, "profile_link"),
        (Kind::User, "addition_0"),
        (Kind::Own, "wave"),
        (Kind::Own, "profile_link"),
        (Kind::RentableBot, "dance"),
        (Kind::OwnPet, "train"),
        (Kind::Pet, "respect"),
        (Kind::OwnPet, "profile_link"),
        (Kind::Pet, "profile_link"),
    ] {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut unit = standing_unit();
        let index = unit.info.index;
        let is_pet = matches!(kind, Kind::Pet | Kind::OwnPet);
        unit.info.kind = match kind {
            Kind::RentableBot => UnitKind::RentableBot,
            Kind::Pet | Kind::OwnPet => UnitKind::Pet,
            _ => UnitKind::User,
        };
        engine.state.units.map.insert(index, unit);
        let selected = Some(Target::Unit(index));
        engine.state.selected = selected;
        let rect = Rect::new(0, 0, 20, 20);
        let button = Node { kind: "button".into(), name: "button".into(), rect, ..Node::default() };
        let row = Node { name: item.into(), rect, children: vec![button], ..Node::default() };
        let mut menu = AvatarMenu {
            window: Some(Window::new(row)),
            unit: Some(index),
            kind,
            pet: is_pet.then(|| PetMenu { info: Default::default(), pet_type: pet::DOG, mode: pet::Mode::Normal, respect_left: 1 }),
            ..AvatarMenu::default()
        };
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" };
        menu.click(&mut ctx, 10, 10);
        assert_eq!(ctx.state.selected, selected, "{kind:?} {item}");
        assert_eq!(menu.window.is_some(), is_pet && item == "profile_link", "{kind:?} {item}");
    }
}

#[test]
fn the_face_of_the_toolbar_closes_the_own_menu_and_the_other_icons_leave_it() {
    let mut engine = Engine::new(Settings::default(), |_| {});
    let mut me = standing_unit();
    me.info.kind = UnitKind::User;
    engine.state.me = Some(Me { id: me.info.web_id, ..Me::default() });
    engine.state.units.map.insert(7, me);
    let mut menu = AvatarMenu { window: Some(Window::new(Node::default())), unit: Some(7), kind: Kind::Own, ..AvatarMenu::default() };
    let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" };
    menu.event(&mut ctx, &Event::Toolbar(ToolbarIcon::Navigator));
    assert!(menu.window.is_some());
    menu.event(&mut ctx, &Event::Toolbar(ToolbarIcon::MeMenu));
    assert!(menu.window.is_none());
}
