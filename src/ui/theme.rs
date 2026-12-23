use super::paint::{Color, Font};
use crate::vault::Kind;

pub const NIGHT: Color = Color::rgb(0x121e39);
pub const INK: Color = Color::rgb(0x15213d);
pub const BLUE: Color = Color::rgb(0x3958e9);
pub const MINT: Color = Color::rgb(0x74ead2);
pub const FOG: Color = Color::rgb(0xf5f7fc);
pub const WHITE: Color = Color::rgb(0xffffff);
pub const TEXT: Color = Color::rgb(0x334263);
pub const MUTED: Color = Color::rgb(0x62708b);
pub const SUBTLE: Color = Color::rgb(0x8491a8);
pub const OUTLINE: Color = Color::rgb(0xdce2ef);
pub const RULE: Color = Color::rgb(0xe8ecf5);
pub const WASH: Color = Color::rgb(0xeef2ff);
pub const NAV_TEXT: Color = Color::rgb(0xc4cee4);
pub const NAV_SUB: Color = Color::rgb(0x95a6c8);
pub const NAV_ACTIVE: Color = Color::rgb(0x2a3b61);
pub const NAV_HOVER: Color = Color::rgb(0x202f50);
pub const ALERT: Color = Color::rgb(0xc43750);
pub const AMBER: Color = Color::rgb(0xf1a431);
pub const TEAL: Color = Color::rgb(0x087e7a);
pub const VIOLET: Color = Color::rgb(0x8252d4);
pub const COPPER: Color = Color::rgb(0xb66431);
pub const DEEP_BLUE: Color = Color::rgb(0x2744c6);
pub const BRIGHT_BLUE: Color = Color::rgb(0x5473fa);

pub const HERO: Font = Font::Bold(28);
pub const TITLE: Font = Font::Bold(22);
pub const SUBHEAD: Font = Font::Bold(18);
pub const EMPHASIS: Font = Font::Bold(15);
pub const BODY: Font = Font::Body(15);
pub const LABEL: Font = Font::Bold(14);
pub const REGULAR: Font = Font::Body(14);
pub const SMALL: Font = Font::Body(13);
pub const CAPTION: Font = Font::Body(12);
pub const KEYCAP: Font = Font::Mono(12);
pub const CODE: Font = Font::Mono(15);
pub const MARK: Font = Font::Wordmark(23);
pub const COUNT: Font = Font::Number(14);
pub const INLINE: f32 = 16.;
pub const SYMBOL: f32 = 18.;
pub const MEDIUM: f32 = 20.;
pub const LARGE: f32 = 24.;
pub const CORNER: f32 = 10.;
pub const SMALL_CORNER: f32 = 7.;
pub const PANEL_CORNER: f32 = 16.;
pub const FOCUS: f32 = 1.5;
pub const HAIR: f32 = 1.;
pub const PADDING: f32 = 16.;
pub const GUTTER: f32 = 24.;
pub const GAP: f32 = 12.;
pub const TIGHT: f32 = 8.;
pub const TINY: f32 = 4.;
pub const HEADING: f32 = 32.;
pub const FIELD_HEIGHT: f32 = 46.;
pub const BUTTON_HEIGHT: f32 = 42.;
pub const ICON_BUTTON: f32 = 34.;
pub const MUTED_TINT: f32 = 0.10;

pub fn accent(kind: Kind) -> Color {
    match kind {
        Kind::Password => BLUE,
        Kind::ApiKey => TEAL,
        Kind::Token => VIOLET,
        Kind::Text => COPPER,
    }
}
