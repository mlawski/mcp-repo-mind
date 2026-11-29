//! Owns the current index snapshot; builds lazily and refreshes with a debounce.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::build::{build, refresh};
use super::model::Index;
use crate::log_warn;
use crate::workspace::{WalkOptions, Workspace};

/// Minimum time between two checks of the file system.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    index: Option<Arc<Index>>,
    checked_at: Option<Instant>,
}

/// Thread-safe access to an always-available, recently refreshed index.
pub struct IndexManager {
    workspace: Workspace,
    options: WalkOptions,
    debounce: Duration,
    state: Mutex<State>,
}

impl IndexManager {
    pub fn new(workspace: Workspace, options: WalkOptions) -> IndexManager {
        IndexManager {
            workspace,
            options,
            debounce: DEFAULT_DEBOUNCE,
            state: Mutex::new(State::default()),
        }
    }

    /// Overrides the refresh debounce (`Duration::ZERO` re-checks on every call).
    pub fn with_debounce(mut self, debounce: Duration) -> IndexManager {
        self.debounce = debounce;
        self
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    /// Returns the current snapshot, building or refreshing it first when due.
    pub fn current(&self) -> Arc<Index> {
        let mut state = self.lock();
        let due = state
            .checked_at
            .is_none_or(|at| at.elapsed() >= self.debounce);
        let index = match state.index.take() {
            Some(index) if !due => index,
            Some(index) => match refresh(&self.workspace, &self.options, &index) {
                Some(next) => Arc::new(next),
                None => index,
            },
            None => Arc::new(build(&self.workspace, &self.options)),
        };
        if due {
            state.checked_at = Some(Instant::now());
        }
        state.index = Some(Arc::clone(&index));
        index
    }

    /// The last snapshot without touching the disk (`None` before the first build).
    pub fn peek(&self) -> Option<Arc<Index>> {
        self.lock().index.clone()
    }

    /// Makes the next `current()` re-check the file system.
    pub fn invalidate(&self) {
        self.lock().checked_at = None;
    }

    /// Builds the index on a background thread so the first tool call is fast.
    pub fn warm_up(self: &Arc<Self>) {
        let manager = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("index-warm-up".into())
            .spawn(move || {
                manager.current();
            });
        if let Err(error) = spawned {
            log_warn!("could not start index warm-up thread: {error}");
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
