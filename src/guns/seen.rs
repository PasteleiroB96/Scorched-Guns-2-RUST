// Short memory of (shot, target) pairs, so an effect happens once per shot even with several pellets.
// Linked to: flight (shields), quirks (point blank push), ammo (effects).

use crate::locks::MutexExt;
use std::sync::Mutex;

pub(super) struct Seen(Mutex<Vec<(u64, u128)>>);

impl Seen {
    pub(super) const fn new() -> Seen {
        Seen(Mutex::new(Vec::new()))
    }

    // True the first time for this pair; only the last 64 are remembered.
    pub(super) fn first(&self, shot: u64, target: u128) -> bool {
        let mut seen = self.0.guard();
        if seen.contains(&(shot, target)) {
            return false;
        }
        if seen.len() >= 64 {
            seen.remove(0);
        }
        seen.push((shot, target));
        true
    }

    pub(super) fn clear(&self) {
        self.0.guard().clear();
    }
}
