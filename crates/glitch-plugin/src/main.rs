//! Demo window: the plugin with a built-in techno loop, no DAW needed.
//! `cargo run --release -p glitch_plugin --features demo -- --backend dummy` runs it silently.

fn main() {
    nih_plug::prelude::nih_export_standalone::<glitch_plugin::GlitchSuture>();
}
