pub const STYLE: &str = "
.stack { gap: 6px; }
.tight { gap: 3px; }
.line { flex-direction: row; gap: 6px; align-items: center; }
.cells { flex-direction: row; gap: 6px; }
.share { flex-grow: 1; width: 0; }
.words { font-size: 12px; color: #000000; }
.note { font-size: 11px; color: #5a5a5a; }
.section { flex-direction: row; gap: 8px; align-items: center; }
.heading { font-size: 13px; color: #397a91; }
.rule { height: 2px; flex-grow: 1; background-color: #d6d5d3ff; }
.push { height: 28px; }
.link { font-size: 12px; color: #397a91; }
.setting { flex-direction: row; gap: 8px; align-items: center; min-height: 34px; padding: 3px 9px 3px 10px; --color: #e3e3e300; }
.tall { gap: 2px; padding: 5px 9px 7px 10px; --color: #e3e3e300; }
.name { font-size: 12px; color: #000000; }
.switch { width: 38px; height: 21px; }
.menu { width: 166px; height: 24px; }
.slide { width: 140px; height: 30px; }
.track { position: absolute; top: 11px; width: 140px; height: 8px; --color: #cccccc00; }
.filled { position: absolute; top: 11px; width: 140px; height: 8px; --color: #418db000; }
.knob { position: absolute; top: 6px; width: 14px; height: 18px; --color: #ffffff00; }
.amount { width: 44px; font-size: 12px; color: #333333; }
.field { padding: 3px 4px; --color: #ffffff00; }
.write { font-size: 12px; color: #000000; }
.dot { width: 17px; height: 17px; }
.tabs { flex-direction: row; gap: 4px; }
.tab-words { font-size: 12px; }
.aside { padding: 6px; --color: #f0f0f000; }
.box { gap: 6px; padding: 8px; --color: #e9e9e900; }
.whole { padding: 4px 8px; --color: #e3e3e300; }
.swatch { width: 44px; height: 22px; }
.bar { height: 14px; }
.card { gap: 6px; padding: 10px 10px 10px 10px; }
.room { padding: 12px 12px 12px 12px; gap: 6px; }
.owner { position: absolute; left: 9px; top: -29px; width: 20px; height: 20px; }
.plate { position: absolute; left: 7px; top: -31px; width: 24px; height: 24px; --color: #a9c9d700; }
";

/// What changes of `STYLE` beside the room, where everything is like the information of a user.
pub const CARD_STYLE: &str = "
.words { font-size: 9px; color: #ffffff; }
.note { font-size: 9px; color: #c8c8c8; }
.heading { font-size: 9px; color: #ffffff; }
.name { font-size: 9px; color: #ffffff; }
.link { font-size: 9px; color: #ffffff; }
.amount { font-size: 9px; color: #ffffff; }
.strong { font-family: Volter Bold; }
.rule { height: 1px; background-color: #333333ff; }
.setting { --color: #66666600; }
.tall { --color: #66666600; }
.whole { --color: #66666600; }
.box { --color: #66666600; }
";
pub const CARD_LETTERS: &str = "9";

pub const ROW_PADDING: i32 = 19;
pub const CARD_PADDING: i32 = 20;
pub const GAP: i32 = 6;
pub const WHOLE_PADDING: i32 = 16;
pub const BOX_PADDING: i32 = 16;
pub const BUTTON_PADDING: i32 = 28;
pub const TAB_PADDING: i32 = 20;
pub const LIST_BAR: i32 = 22;
pub const FRAME_PADDING: i32 = 32;
pub const LINE_HEIGHT: i32 = 16;
