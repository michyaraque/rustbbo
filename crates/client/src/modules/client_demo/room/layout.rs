pub const OVERLAYS: &str = "demo.overlays";
pub const DOORBELL: &str = "demo.doorbell";
pub(super) const DOORBELL_VISITORS: [&str; 2] = ["Visitor", "Guest"];
pub const MODEL: &str = "xxxxxxxxxxxxx\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxx0000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx111100000\rxxxx222200000\rxxxx222200000\rxxxxxxxxxxxxx\r";
pub const DOOR: (i32, i32) = (3, 5);
pub(super) const FLOOR_SIT: f64 = 0.5;

pub(super) const FURNI: &[(&str, i32, i32, f64, i32, &str)] = &[
    ("chair_norja", 6, 3, 0.0, 2, "0"),
    ("chair_norja*2", 8, 3, 0.0, 6, "0"),
    ("table_norja_med", 7, 3, 0.0, 0, "0"),
    ("bed_polyfon", 5, 1, 0.0, 4, "0"),
    ("plant_big_cactus", 12, 1, 0.0, 0, "0"),
    ("rare_dragonlamp*1", 4, 4, 0.0, 2, "1"),
    ("chair_norja*7", 6, 10, 2.0, 2, "0"),
    ("chair_norja*5", 7, 10, 2.0, 2, "0"),
    ("wf_label", 8, 6, 0.0, 0, "0"),
];

pub(super) const WALL: &[(&str, &str, &str)] = &[
    ("window_skyscraper", ":w=3,2 l=6,58 l", "0"),
    ("hc_wall_lamp", ":w=7,0 l=14,52 r", "1"),
    ("wallmirror", ":w=10,0 l=8,46 r", "0"),
    ("industrialfan", ":w=3,7 l=10,50 l", "1"),
    ("poster", ":w=8,0 l=2,30 r", "500"),
];
