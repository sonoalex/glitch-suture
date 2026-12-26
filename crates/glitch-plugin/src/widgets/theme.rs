//! Colours: black, concrete and steel, with a worn colour per lane. Rust is only for what is sounding right now.
//! Keep in sync with `editor.css`.

use nih_plug_vizia::vizia::vg;

pub type Rgb = (u8, u8, u8);

pub const BLACK: Rgb = (0x0a, 0x0a, 0x0a);
/// Knob tracks.
pub const TRACK: Rgb = (0x2a, 0x2a, 0x28);
pub const CONCRETE: Rgb = (0xcf, 0xcc, 0xc3);
pub const STEEL: Rgb = (0x7c, 0x83, 0x8a);
pub const LIVE: Rgb = (0xb4, 0x45, 0x2f);

/// A worn colour per lane, for the edges of its blocks and its switch. None is close to rust.
pub const LANES: [Rgb; glitch_core::LANES] = [
    (0xbd, 0xa2, 0x5c),
    (0x97, 0xa3, 0x62),
    (0x6c, 0xa0, 0x7c),
    (0x5c, 0x9c, 0x9c),
    (0x68, 0x92, 0xb8),
    (0x82, 0x86, 0xbe),
    (0xa2, 0x7e, 0xb2),
    (0xb8, 0x80, 0x98),
    (0xa8, 0x90, 0x78),
];

pub fn vg((r, g, b): Rgb) -> vg::Color {
    vg::Color::rgb(r, g, b)
}

pub fn vga((r, g, b): Rgb, alpha: u8) -> vg::Color {
    vg::Color::rgba(r, g, b, alpha)
}
