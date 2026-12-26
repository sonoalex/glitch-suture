//! Glitch Suture engine: a grid of blocks, each one an effect that works for some sixteenths.
//!
//! No allocation, locks or system calls after construction, and no latency.

pub mod engine;
pub mod fill;
pub mod fx;
pub mod pattern;
pub mod random;
pub mod ring;
pub mod scope;
pub mod split;

pub use engine::{Engine, Settings, Transport};
pub use fill::{Fill, FILLS};
pub use pattern::{
    factory, Block, Grid, Lane, Pattern, FACTORY_NAMES, LANES, LANE_NAMES, LENGTHS, PATTERNS, STEPS,
};
pub use random::{mutate, random, Style, STYLES};
pub use scope::{Peaks, Range, Scope, BINS};
