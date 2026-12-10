pub mod csv;
pub mod pgm;
pub mod terminal;
pub mod terrain;
pub mod trainer;

use std::time::{SystemTime, UNIX_EPOCH};

pub fn main_result(run: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>) {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

pub fn random_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^ (value >> 31)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        let bound = bound as u64;
        loop {
            let value = self.next_u64();
            if value >= bound.wrapping_neg() % bound {
                return (value % bound) as usize;
            }
        }
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}
