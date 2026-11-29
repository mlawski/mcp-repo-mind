//! Records the estimated savings of every successful call of a wrapped tool.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::estimate::estimate_savings;
use crate::context::AppContext;
use crate::log_warn;
use crate::tools::{Tool, ToolError, ToolSpec};

/// A tool whose results are metered; the text is passed through unchanged.
pub struct Metered<T> {
    inner: T,
    name: &'static str,
    ctx: Arc<AppContext>,
    warned: AtomicBool,
}

impl<T: Tool> Metered<T> {
    pub fn new(inner: T, ctx: Arc<AppContext>) -> Self {
        let name = inner.spec().name;
        Metered {
            inner,
            name,
            ctx,
            warned: AtomicBool::new(false),
        }
    }

    fn record(&self, text: &str) {
        let index = self
            .ctx
            .index
            .peek()
            .unwrap_or_else(|| self.ctx.index.current());
        let estimate = estimate_savings(&index, text);
        let Err(error) = self.ctx.learnings.record_savings(
            self.name,
            estimate.baseline_tokens,
            estimate.output_tokens,
        ) else {
            return;
        };
        if !self.warned.swap(true, Ordering::Relaxed) {
            log_warn!("could not record token savings of {}: {error}", self.name);
        }
    }
}

impl<T: Tool> Tool for Metered<T> {
    fn spec(&self) -> ToolSpec {
        self.inner.spec()
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let text = self.inner.call(args)?;
        self.record(&text);
        Ok(text)
    }
}
