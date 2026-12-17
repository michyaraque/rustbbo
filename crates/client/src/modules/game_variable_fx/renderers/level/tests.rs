use super::*;

#[test]
fn path_display_splits_level_and_fraction() {
    let mut a = PathAnimator::default();
    a.snap_to(PathSample::new(3.0, 0.25, false, Some(10.0)), 0.0);
    assert_eq!((a.level(), a.progress()), (3, 0.25));
    a.set_target(PathSample::new(5.0, 0.0, false, None), 0.0);
    a.path.update(200.0);
    assert!(a.path() > 3.25 && a.path() < 5.0);
    let maxed = PathSample::new(4.0, 1.0, true, None);
    assert_eq!(maxed.path(), 4.0);
}

#[test]
fn badge_grows_with_its_digits() {
    assert_eq!((badge_width(1), badge_width(2), badge_width(3)), (21, 27, 35));
}

#[test]
fn number_plans_shrink_to_fit() {
    assert_eq!(render_plan("120", "500", 61).key, "full:120/500");
    let narrow = render_plan("12345", "99999", 20);
    assert!(narrow.key.starts_with("truncated:"));
    assert!(narrow.width <= 20);
    assert_eq!(measure("1/2"), 4 + 12 + 7 - 2);
}

#[test]
fn number_progress_shows_ellipsis_between_levels() {
    let mut n = NumberProgress::default();
    n.snap_to(100.0, PathSample::new(1.0, 0.5, false, None), 50.0);
    n.set_target(200.0, PathSample::new(3.0, 0.5, false, None), 100.0, 1.5);
    assert_eq!(n.display(1.5).1, "100");
    assert_eq!(n.display(2.2).1, "...");
    assert_eq!(n.display(3.5), ("100".to_string(), "200".to_string()));
}
