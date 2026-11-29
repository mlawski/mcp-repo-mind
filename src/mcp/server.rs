//! The async stdio server loop: framing, concurrency, cancellation, shutdown.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinError, JoinSet};

use super::dispatch::{Action, Dispatcher};
use super::handlers;
use super::jsonrpc::{self, INTERNAL_ERROR, INVALID_REQUEST, Id, PARSE_ERROR, RpcError};
use super::transport::{self, Frame, LineReader};
use super::version::Era;
use crate::tools::{Tool, ToolRegistry};
use crate::{log_debug, log_error, log_warn};

type Pending = Arc<Mutex<HashMap<Id, AbortHandle>>>;

/// Serves MCP over `reader`/`writer` until `reader` reaches EOF.
pub async fn serve<R, W>(reader: R, writer: W, registry: Arc<ToolRegistry>) -> io::Result<()>
where
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (tx, rx) = mpsc::unbounded_channel();
    let writer_task = tokio::spawn(write_loop(writer, rx));
    let mut inflight = Inflight {
        tasks: JoinSet::new(),
        pending: Arc::default(),
        tx,
    };
    let mut dispatcher = Dispatcher::new(registry);
    let mut lines = LineReader::new(reader);

    loop {
        inflight.reap();
        let line = match lines.next_frame().await? {
            Frame::Eof => break,
            Frame::TooLarge => {
                let error = RpcError::new(INVALID_REQUEST, "Message exceeds the 8 MiB limit");
                inflight.send(jsonrpc::failure(None, &error));
                continue;
            }
            Frame::InvalidUtf8 => {
                let error = RpcError::new(PARSE_ERROR, "Message is not valid UTF-8");
                inflight.send(jsonrpc::failure(None, &error));
                continue;
            }
            Frame::Line(line) => line,
        };
        if line.trim().is_empty() {
            continue;
        }
        match dispatcher.handle_line(&line) {
            Action::Reply(message) => inflight.send(message),
            Action::CallTool {
                id,
                era,
                tool,
                args,
            } => inflight.start(id, era, tool, args),
            Action::Cancel(id) => inflight.cancel(&id),
            Action::Nothing => {}
        }
    }

    log_debug!("stdin closed; waiting for in-flight tool calls");
    inflight.drain().await;
    drop(inflight);
    writer_task.await.map_err(io::Error::other)?
}

async fn write_loop<W: AsyncWrite + Unpin>(
    mut writer: W,
    mut rx: mpsc::UnboundedReceiver<Value>,
) -> io::Result<()> {
    while let Some(message) = rx.recv().await {
        match transport::write_message(&mut writer, &message).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                log_debug!("stdout closed by the client");
                return Ok(());
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Tool calls that are currently running.
struct Inflight {
    tasks: JoinSet<()>,
    pending: Pending,
    tx: mpsc::UnboundedSender<Value>,
}

impl Inflight {
    fn send(&self, message: Value) {
        if self.tx.send(message).is_err() {
            log_warn!("dropping a response: the writer has stopped");
        }
    }

    fn start(&mut self, id: Id, era: Era, tool: Arc<dyn Tool>, args: Value) {
        let mut pending = lock(&self.pending);
        if pending.contains_key(&id) {
            let error = RpcError::new(INVALID_REQUEST, "Duplicate id of an in-flight request");
            self.send(jsonrpc::failure(Some(&id), &error));
            return;
        }
        let task_id = id.clone();
        let task_pending = Arc::clone(&self.pending);
        let tx = self.tx.clone();
        let handle = self.tasks.spawn(async move {
            let name = tool.spec().name;
            let outcome = tokio::task::spawn_blocking(move || tool.call(args)).await;
            let message = match outcome {
                Ok(result) => jsonrpc::success(
                    &task_id,
                    handlers::finish(era, handlers::tool_call_result(result)),
                ),
                Err(error) => panic_response(&task_id, name, error),
            };
            if lock(&task_pending).remove(&task_id).is_some() {
                let _ = tx.send(message);
            }
        });
        pending.insert(id, handle);
    }

    fn cancel(&self, id: &Id) {
        match lock(&self.pending).remove(id) {
            Some(handle) => {
                handle.abort();
                log_debug!("cancelled request {id:?}");
            }
            None => log_debug!("cancel for unknown or finished request {id:?}"),
        }
    }

    fn reap(&mut self) {
        while let Some(result) = self.tasks.try_join_next() {
            log_task_end(result);
        }
    }

    async fn drain(&mut self) {
        while let Some(result) = self.tasks.join_next().await {
            log_task_end(result);
        }
    }
}

fn panic_response(id: &Id, tool: &str, error: JoinError) -> Value {
    let detail = if error.is_panic() {
        let payload = error.into_panic();
        payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_string())
    } else {
        "task cancelled".to_string()
    };
    log_error!("tool '{tool}' failed: {detail}");
    let error = RpcError::new(INTERNAL_ERROR, format!("Tool '{tool}' crashed: {detail}"));
    jsonrpc::failure(Some(id), &error)
}

fn log_task_end(result: Result<(), JoinError>) {
    if let Err(error) = result
        && !error.is_cancelled()
    {
        log_error!("tool task failed: {error}");
    }
}

fn lock(pending: &Mutex<HashMap<Id, AbortHandle>>) -> MutexGuard<'_, HashMap<Id, AbortHandle>> {
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}
