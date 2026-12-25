//! The eight patterns of a plugin instance: saved in the project, and laid out for the audio
//! thread.

use glitch_core::{factory, Grid, Pattern, PATTERNS};
use nih_plug::params::persist::PersistentField;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::RwLock;

pub struct PatternBank {
    patterns: RwLock<Vec<Pattern>>,
    grids: Vec<Grid>,
    version: AtomicU32,
}

impl Default for PatternBank {
    fn default() -> Self {
        let patterns: Vec<Pattern> = (0..PATTERNS).map(factory).collect();
        Self {
            grids: patterns.iter().map(Grid::new).collect(),
            patterns: RwLock::new(patterns),
            version: AtomicU32::new(0),
        }
    }
}

impl PatternBank {
    /// Audio thread: no locks.
    pub fn grid(&self, i: usize) -> &Grid {
        &self.grids[i.min(PATTERNS - 1)]
    }

    pub fn get(&self, i: usize) -> Pattern {
        self.patterns.read().unwrap_or_else(|e| e.into_inner())[i].clone()
    }

    pub fn set_pattern(&self, i: usize, p: Pattern) {
        debug_assert!(p.is_valid());
        self.grids[i].bake(&p);
        self.patterns.write().unwrap_or_else(|e| e.into_inner())[i] = p;
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    /// Changes with every edit and project load.
    pub fn version(&self) -> u32 {
        self.version.load(Ordering::Relaxed)
    }
}

impl<'a> PersistentField<'a, Vec<Pattern>> for PatternBank {
    /// Loads saved patterns; a missing or damaged one falls back to the factory's.
    fn set(&self, saved: Vec<Pattern>) {
        let mut saved = saved.into_iter();
        for i in 0..PATTERNS {
            let p = saved.next().filter(Pattern::is_valid);
            self.set_pattern(i, p.unwrap_or_else(|| factory(i)));
        }
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Vec<Pattern>) -> R,
    {
        f(&self.patterns.read().unwrap_or_else(|e| e.into_inner()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glitch_core::{Block, Lane};

    #[test]
    fn edits_survive_a_save_and_reach_the_audio_thread() {
        let a = PatternBank::default();
        let mut p = Pattern {
            steps: 32,
            blocks: vec![],
        };
        p.put(Block {
            lane: Lane::Tape as u8,
            start: 20,
            len: 4,
            amount: 70,
        });
        a.set_pattern(3, p.clone());
        let json = a.map(|s| serde_json::to_string(s).unwrap());
        let b = PatternBank::default();
        b.set(serde_json::from_str(&json).unwrap());
        assert_eq!(b.get(3), p);
        let hit = b.grid(3).hit(Lane::Tape as usize, 22).unwrap();
        assert_eq!((hit.start, hit.len, hit.amount), (20, 4, 0.7));
        assert_eq!(b.grid(3).steps(), 32);
    }

    #[test]
    fn damaged_projects_fall_back_to_the_factory() {
        let b = PatternBank::default();
        b.set(vec![Pattern {
            steps: 5,
            blocks: vec![],
        }]);
        assert_eq!(b.get(0), factory(0));
    }
}
