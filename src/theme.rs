//! Authentic Teenage Engineering OP-1 Field / OP-XY palette:
//! Pure pitch-black OLED ground, whisper-thin hairlines, single Swiss neo-grotesk voice,
//! and the 4 functional OP-1 encoder colors.

pub const BG: u32 = 0x000000;
pub const HAIRLINE: u32 = 0x1E1E20;
pub const HAIRLINE_HI: u32 = 0x36363A;
pub const PILL_BG: u32 = 0x141416;
pub const PRESSED_BG: u32 = 0x26262A;
pub const DOT_GRID: u32 = 0x1A1A1E;

pub const INK: u32 = 0xF5F5F2;
pub const INK_DIM: u32 = 0x7A7A80;
pub const INK_MUTE: u32 = 0x424248;

// OP-1 Field 4-channel functional accents
pub const ORANGE: u32 = 0xFF5200; // nozzle / active filament / primary
pub const ORANGE_DIM: u32 = 0x3A1504;
pub const BLUE: u32 = 0x3BA4FF; // bed / Z / cooling
pub const BLUE_DIM: u32 = 0x0B243B;
pub const GREEN: u32 = 0x3CE07A; // chamber / ready / ok
pub const GREEN_DIM: u32 = 0x0A2E18;
pub const WHITE: u32 = 0xEBEBE6; // fans / neutral
pub const WHITE_DIM: u32 = 0x2A2A2E;

pub const RED: u32 = 0xFF3326; // e-stop / error only
pub const AMBER: u32 = 0xFFB800; // pause / warm warning

pub const TOP_BAR_H: i32 = 24;
pub const NAV_BAR_H: i32 = 34;
pub const CONTENT_Y: i32 = TOP_BAR_H;
pub const CONTENT_H: i32 = 300 - TOP_BAR_H - NAV_BAR_H; // 242px
