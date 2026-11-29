//! Small MRU cache of rankings keyed by (index generation, scope).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::symbols::{Ranking, rank};
use crate::index::Index;

/// Number of rankings kept.
pub const CACHE_SLOTS: usize = 4;

/// Thread-safe ranking cache; most recently used entry last.
#[derive(Default)]
pub struct RankCache {
    entries: Mutex<Vec<Arc<Ranking>>>,
}

impl RankCache {
    pub fn new() -> RankCache {
        RankCache::default()
    }

    /// Returns the ranking of `index` for `scope`, computing it on a miss.
    pub fn get(&self, index: &Index, scope: &str) -> Arc<Ranking> {
        {
            let mut entries = self.lock();
            let hit = entries
                .iter()
                .position(|r| r.generation == index.generation && r.scope == scope);
            if let Some(position) = hit {
                let ranking = entries.remove(position);
                entries.push(Arc::clone(&ranking));
                return ranking;
            }
        }
        let ranking = Arc::new(rank(index, scope));
        let mut entries = self.lock();
        entries.retain(|r| r.generation == index.generation && r.scope != scope);
        entries.push(Arc::clone(&ranking));
        if entries.len() > CACHE_SLOTS {
            entries.remove(0);
        }
        ranking
    }

    /// Number of cached rankings.
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Arc<Ranking>>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
