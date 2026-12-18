//! Colour palette inspired by Material 3 mail clients. Light and dark share one set of roles.
use crate::gfx::Color;

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color,
    pub surface: Color,
    pub surface2: Color,
    pub nav_hover: Color,
    pub nav_active: Color,
    pub nav_active_text: Color,
    pub compose: Color,
    pub compose_text: Color,
    pub search: Color,
    pub search_focus: Color,
    pub text: Color,
    pub text2: Color,
    pub text3: Color,
    pub line: Color,
    pub row_read: Color,
    pub row_hover: Color,
    pub row_selected: Color,
    pub row_checked: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub star: Color,
    pub danger: Color,
    pub chip: Color,
    pub snack: Color,
    pub snack_text: Color,
    pub snack_action: Color,
    pub scrim: Color,
    pub field: Color,
    pub field_line: Color,
    pub link: Color,
    pub selection: Color,
    pub success: Color,
}
pub const LIGHT: Theme = Theme {
    dark: false,
    bg: Color::rgb(0xf6f8fc),
    surface: Color::rgb(0xffffff),
    surface2: Color::rgb(0xf2f6fc),
    nav_hover: Color::rgb(0xe9ecf1),
    nav_active: Color::rgb(0xd3e3fd),
    nav_active_text: Color::rgb(0x041e49),
    compose: Color::rgb(0xc2e7ff),
    compose_text: Color::rgb(0x001d35),
    search: Color::rgb(0xe9eef6),
    search_focus: Color::rgb(0xffffff),
    text: Color::rgb(0x1f1f1f),
    text2: Color::rgb(0x444746),
    text3: Color::rgb(0x747775),
    line: Color::rgb(0xe3e6ea),
    row_read: Color::rgb(0xf2f6fc),
    row_hover: Color::rgb(0xeaeef5),
    row_selected: Color::rgb(0xd3e3fd),
    row_checked: Color::rgb(0xc2dbff),
    accent: Color::rgb(0x0b57d0),
    accent_text: Color::rgb(0xffffff),
    star: Color::rgb(0xe8a600),
    danger: Color::rgb(0xb3261e),
    chip: Color::rgb(0xe8eaed),
    snack: Color::rgb(0x303030),
    snack_text: Color::rgb(0xf2f2f2),
    snack_action: Color::rgb(0xa8c7fa),
    scrim: Color(0x000000, 0.32),
    field: Color::rgb(0xffffff),
    field_line: Color::rgb(0xc4c7c5),
    link: Color::rgb(0x0b57d0),
    selection: Color(0x0b57d0, 0.22),
    success: Color::rgb(0x146c2e),
};
pub const DARK: Theme = Theme {
    dark: true,
    bg: Color::rgb(0x131416),
    surface: Color::rgb(0x1e1f22),
    surface2: Color::rgb(0x191a1c),
    nav_hover: Color::rgb(0x2a2c30),
    nav_active: Color::rgb(0x0f3d67),
    nav_active_text: Color::rgb(0xd3e3fd),
    compose: Color::rgb(0x0f4a7a),
    compose_text: Color::rgb(0xd7ecff),
    search: Color::rgb(0x26282b),
    search_focus: Color::rgb(0x2e3134),
    text: Color::rgb(0xe8eaed),
    text2: Color::rgb(0xc4c7c5),
    text3: Color::rgb(0x8e918f),
    line: Color::rgb(0x34363a),
    row_read: Color::rgb(0x191a1c),
    row_hover: Color::rgb(0x2a2c30),
    row_selected: Color::rgb(0x163657),
    row_checked: Color::rgb(0x1d4370),
    accent: Color::rgb(0xa8c7fa),
    accent_text: Color::rgb(0x062e6f),
    star: Color::rgb(0xfdd663),
    danger: Color::rgb(0xf2b8b5),
    chip: Color::rgb(0x34363a),
    snack: Color::rgb(0xe6e6e6),
    snack_text: Color::rgb(0x1f1f1f),
    snack_action: Color::rgb(0x0b57d0),
    scrim: Color(0x000000, 0.55),
    field: Color::rgb(0x2e3134),
    field_line: Color::rgb(0x5f6368),
    link: Color::rgb(0x8ab4f8),
    selection: Color(0x8ab4f8, 0.32),
    success: Color::rgb(0x6dd58c),
};
/// Avatar colours, picked by a stable hash of the sender.
pub const AVATARS: [u32; 12] = [
    0x1a73e8, 0xd93025, 0x188038, 0xe37400, 0x9334e6, 0x007b83, 0xc5221f, 0x0b8043, 0x8430ce,
    0x1967d2, 0xb06000, 0x3c4043,
];
pub fn avatar(seed: &str) -> Color {
    let mut h: u32 = 2166136261;
    for b in seed.to_lowercase().bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    Color::rgb(AVATARS[(h % AVATARS.len() as u32) as usize])
}

/// Segoe Fluent Icons / MDL2 code points.
pub mod icon {
    pub const MENU: char = '\u{E700}';
    pub const MAIL: char = '\u{E715}';
    pub const INBOX: char = '\u{E715}';
    pub const SEND: char = '\u{E724}';
    pub const EDIT: char = '\u{E70F}';
    pub const SEARCH: char = '\u{E721}';
    pub const SETTINGS: char = '\u{E713}';
    pub const REFRESH: char = '\u{E72C}';
    pub const BACK: char = '\u{E72B}';
    pub const REPLY: char = '\u{E97A}';
    pub const REPLY_ALL: char = '\u{E8C2}';
    pub const FORWARD: char = '\u{E7A6}';
    pub const DELETE: char = '\u{E74D}';
    pub const ARCHIVE: char = '\u{E7B8}';
    pub const STAR: char = '\u{E734}';
    pub const STAR_FILL: char = '\u{E735}';
    pub const CLOCK: char = '\u{E823}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const MOVE: char = '\u{E8DE}';
    pub const TAG: char = '\u{E8EC}';
    pub const MORE: char = '\u{E712}';
    pub const MORE_V: char = '\u{E10C}';
    pub const ATTACH: char = '\u{E723}';
    pub const READ: char = '\u{E8C3}';
    pub const UNREAD: char = '\u{E715}';
    pub const SPAM: char = '\u{E783}';
    pub const DRAFT: char = '\u{E7C3}';
    pub const ADD: char = '\u{E710}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const BOX: char = '\u{E739}';
    pub const BOX_CHECK: char = '\u{E73A}';
    pub const BOX_PART: char = '\u{E73C}';
    pub const PERSON: char = '\u{E77B}';
    pub const PEOPLE: char = '\u{E716}';
    pub const BOLD: char = '\u{E8DD}';
    pub const ITALIC: char = '\u{E8DB}';
    pub const UNDERLINE: char = '\u{E8DC}';
    pub const BELL: char = '\u{EA8F}';
    pub const BELL_OFF: char = '\u{E7ED}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const SAVE: char = '\u{E74E}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const LEFT: char = '\u{E76B}';
    pub const RIGHT: char = '\u{E76C}';
    pub const SUN: char = '\u{E706}';
    pub const MOON: char = '\u{E708}';
    pub const OUTBOX: char = '\u{E898}';
    pub const UNDO: char = '\u{E7A7}';
    pub const LINK: char = '\u{E71B}';
    pub const COPY: char = '\u{E8C8}';
    pub const ZOOM_IN: char = '\u{E8A3}';
    pub const ZOOM_OUT: char = '\u{E71F}';
    pub const EXPAND: char = '\u{E740}';
    pub const SHRINK: char = '\u{E73F}';
    pub const MINIMIZE: char = '\u{E921}';
    pub const HELP: char = '\u{E897}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const BLOCK: char = '\u{E733}';
    pub const FILTER: char = '\u{E9E9}';
    pub const LOCK: char = '\u{E1F6}';
    pub const SHIELD: char = '\u{EA18}';
    pub const IMAGE: char = '\u{EB9F}';
    pub const OPEN: char = '\u{E8A7}';
    pub const SPLIT: char = '\u{E89F}';
    pub const CLOUD: char = '\u{E753}';
    pub const WARNING: char = '\u{E7BA}';
    pub const INFO: char = '\u{E946}';
    pub const KEY: char = '\u{E8D7}';
    pub const PRINT: char = '\u{E749}';
    pub const SEL_ALL: char = '\u{E8B3}';
    pub const CONVERSATION: char = '\u{E8BD}';
    pub const REMINDER: char = '\u{EA8F}';
    pub const FILE: char = '\u{E8A5}';
    pub const SYNC: char = '\u{E895}';
    pub const POWER: char = '\u{E7E8}';
    pub const EYE: char = '\u{E7B3}';
    pub const HIDE: char = '\u{ED1A}';
    pub const SERVER: char = '\u{E968}';
}
