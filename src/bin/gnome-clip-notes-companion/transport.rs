use crate::config::{ClientConfig, ConnectionMode};
use crate::protocol::{
    build_remote_bridge_command, resolve_local_bridge_path, validate_ssh_host, BridgeErrorInfo,
    PingResult,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub enum BridgeEvent {
    Connected(PingResult),
    Changed,
    Disconnected(String),
}

type PendingCallback = Box<dyn FnOnce(Result<Value, BridgeErrorInfo>)>;

enum InboundMsg {
    Response {
        id: u64,
        result: Result<Value, BridgeErrorInfo>,
    },
    Event(BridgeEvent),
}

static NEXT_CLIENT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static ACTIVE_CLIENTS: RefCell<HashMap<u64, Weak<ClientRuntime>>> = RefCell::new(HashMap::new());
}

struct ClientRuntime {
    pending: RefCell<HashMap<u64, PendingCallback>>,
    on_event: Rc<dyn Fn(BridgeEvent)>,
    queue: Arc<Mutex<VecDeque<InboundMsg>>>,
    wake_pending: Arc<AtomicBool>,
}

impl ClientRuntime {
    fn drain(&self) {
        self.wake_pending.store(false, Ordering::SeqCst);
        loop {
            let msg = match self.queue.lock() {
                Ok(mut q) => q.pop_front(),
                Err(_) => None,
            };
            let Some(msg) = msg else {
                break;
            };
            match msg {
                InboundMsg::Response { id, result } => {
                    let cb = self.pending.borrow_mut().remove(&id);
                    if let Some(cb) = cb {
                        cb(result);
                    }
                }
                InboundMsg::Event(event) => {
                    (self.on_event)(event);
                }
            }
        }
    }

    fn drain_pending_with_error(&self, reason: &str) {
        let callbacks: Vec<PendingCallback> = self
            .pending
            .borrow_mut()
            .drain()
            .map(|(_, cb)| cb)
            .collect();
        for cb in callbacks {
            cb(Err(BridgeErrorInfo::disconnected(reason)));
        }
    }
}

fn push_inbound(
    client_id: u64,
    queue: &Arc<Mutex<VecDeque<InboundMsg>>>,
    wake_pending: &Arc<AtomicBool>,
    msg: InboundMsg,
) {
    if let Ok(mut q) = queue.lock() {
        q.push_back(msg);
    }
    if !wake_pending.swap(true, Ordering::SeqCst) {
        glib::idle_add_once(move || {
            let runtime =
                ACTIVE_CLIENTS.with(|map| map.borrow().get(&client_id).and_then(Weak::upgrade));
            if let Some(runtime) = runtime {
                runtime.drain();
            }
        });
    }
}

struct TransportInner {
    next_id: AtomicU64,
    closed: AtomicBool,
    stderr_tail: Mutex<VecDeque<String>>,
    child: Mutex<Option<Child>>,
    writer_tx: Mutex<Option<mpsc::Sender<String>>>,
}

impl TransportInner {
    fn new(child: Child, writer_tx: mpsc::Sender<String>) -> Self {
        Self {
            next_id: AtomicU64::new(1),
            closed: AtomicBool::new(false),
            stderr_tail: Mutex::new(VecDeque::new()),
            child: Mutex::new(Some(child)),
            writer_tx: Mutex::new(Some(writer_tx)),
        }
    }

    fn push_stderr(&self, line: String) {
        if let Ok(mut tail) = self.stderr_tail.lock() {
            if tail.len() >= 8 {
                tail.pop_front();
            }
            tail.push_back(line);
        }
    }

    fn stderr_summary(&self) -> String {
        let Ok(tail) = self.stderr_tail.lock() else {
            return String::new();
        };
        tail.iter().cloned().collect::<Vec<_>>().join(" | ")
    }

    fn shutdown(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Ok(mut tx) = self.writer_tx.lock() {
            tx.take();
        }
        if let Ok(mut child_guard) = self.child.lock() {
            if let Some(mut child) = child_guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

pub struct BridgeClient {
    client_id: u64,
    inner: Arc<TransportInner>,
    runtime: Rc<ClientRuntime>,
}

fn build_command(config: &ClientConfig) -> Result<Command, String> {
    match config.mode {
        ConnectionMode::Local => {
            let path = resolve_local_bridge_path(&config.bridge_path);
            let mut cmd = Command::new(path);
            cmd.arg("--bridge");
            Ok(cmd)
        }
        ConnectionMode::Ssh => {
            let host = validate_ssh_host(&config.ssh_host)?;
            let remote_cmd = build_remote_bridge_command(&config.remote_bridge_path)?;
            let mut cmd = Command::new("ssh");
            cmd.args([
                "-T",
                "-o",
                "BatchMode=yes",
                "-o",
                "ServerAliveInterval=10",
                "-o",
                "ServerAliveCountMax=2",
                "-o",
                "ConnectTimeout=10",
                "--",
            ])
            .arg(host)
            .arg(remote_cmd);
            Ok(cmd)
        }
    }
}

impl BridgeClient {
    pub fn connect(
        config: &ClientConfig,
        on_event: Rc<dyn Fn(BridgeEvent)>,
    ) -> Result<Rc<Self>, String> {
        let cmd = build_command(config)?;
        Self::spawn_with_command(cmd, on_event)
    }

    fn spawn_with_command(
        mut cmd: Command,
        on_event: Rc<dyn Fn(BridgeEvent)>,
    ) -> Result<Rc<Self>, String> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to launch bridge process: {e}"))?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Bridge stdin unavailable".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Bridge stdout unavailable".to_string())?;
        let stderr = child.stderr.take();

        let (writer_tx, writer_rx) = mpsc::channel::<String>();
        let inner = Arc::new(TransportInner::new(child, writer_tx));
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let wake_pending = Arc::new(AtomicBool::new(false));
        let client_id = NEXT_CLIENT_ID.fetch_add(1, Ordering::SeqCst);

        let runtime = Rc::new(ClientRuntime {
            pending: RefCell::new(HashMap::new()),
            on_event,
            queue: Arc::clone(&queue),
            wake_pending: Arc::clone(&wake_pending),
        });
        ACTIVE_CLIENTS.with(|map| {
            map.borrow_mut().insert(client_id, Rc::downgrade(&runtime));
        });

        // Writer thread
        thread::spawn(move || {
            for line in writer_rx {
                if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        });

        // Stderr collector thread
        if let Some(stderr) = stderr {
            let err_inner = Arc::clone(&inner);
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        err_inner.push_stderr(trimmed.to_string());
                    }
                }
            });
        }

        // Reader thread
        let reader_inner = Arc::clone(&inner);
        let reader_queue = Arc::clone(&queue);
        let reader_wake = Arc::clone(&wake_pending);
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else {
                    break;
                };
                if line.trim().is_empty() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                match val.get("type").and_then(Value::as_str) {
                    Some("event") => {
                        if val.get("event").and_then(Value::as_str) == Some("changed") {
                            push_inbound(
                                client_id,
                                &reader_queue,
                                &reader_wake,
                                InboundMsg::Event(BridgeEvent::Changed),
                            );
                        }
                    }
                    Some("response") => {
                        let Some(id) = val.get("request_id").and_then(Value::as_u64) else {
                            continue;
                        };
                        let ok = val.get("ok").and_then(Value::as_bool).unwrap_or(false);
                        let result = if ok {
                            Ok(val.get("result").cloned().unwrap_or(Value::Null))
                        } else {
                            Err(val
                                .get("error")
                                .cloned()
                                .and_then(|v| serde_json::from_value::<BridgeErrorInfo>(v).ok())
                                .unwrap_or_else(|| {
                                    BridgeErrorInfo::protocol("Unknown bridge error")
                                }))
                        };
                        push_inbound(
                            client_id,
                            &reader_queue,
                            &reader_wake,
                            InboundMsg::Response { id, result },
                        );
                    }
                    _ => {}
                }
            }

            let was_closed = reader_inner.closed.swap(true, Ordering::SeqCst);
            if !was_closed {
                let status_note = reader_inner
                    .child
                    .lock()
                    .ok()
                    .and_then(|mut guard| guard.as_mut().and_then(|c| c.try_wait().ok().flatten()))
                    .map(|s| format!("Bridge exited ({s})"));
                let stderr_note = reader_inner.stderr_summary();
                let reason = match (stderr_note.is_empty(), status_note) {
                    (false, Some(st)) => format!("{st}: {stderr_note}"),
                    (false, None) => stderr_note,
                    (true, Some(st)) => st,
                    (true, None) => "Bridge connection lost".to_string(),
                };
                push_inbound(
                    client_id,
                    &reader_queue,
                    &reader_wake,
                    InboundMsg::Event(BridgeEvent::Disconnected(reason)),
                );
            }
        });

        let client = Rc::new(Self {
            client_id,
            inner,
            runtime,
        });

        let ping_runtime = Rc::downgrade(&client.runtime);
        client.call::<PingResult, _>("ping", json!({}), move |result| {
            let Some(rt) = ping_runtime.upgrade() else {
                return;
            };
            match result {
                Ok(ping) => (rt.on_event)(BridgeEvent::Connected(ping)),
                Err(err) => {
                    let msg = if err.message.is_empty() {
                        err.code
                    } else {
                        err.message
                    };
                    (rt.on_event)(BridgeEvent::Disconnected(msg));
                }
            }
        });
        Ok(client)
    }

    pub fn call<T, F>(&self, method: &str, params: Value, cb: F)
    where
        T: DeserializeOwned + 'static,
        F: FnOnce(Result<T, BridgeErrorInfo>) + 'static,
    {
        if self.inner.closed.load(Ordering::SeqCst) {
            let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
            self.runtime.pending.borrow_mut().insert(
                id,
                Box::new(move |raw| {
                    let mapped = raw.and_then(|val| {
                        serde_json::from_value(val).map_err(|e| {
                            BridgeErrorInfo::protocol(format!("Invalid response: {e}"))
                        })
                    });
                    cb(mapped);
                }),
            );
            push_inbound(
                self.client_id,
                &self.runtime.queue,
                &self.runtime.wake_pending,
                InboundMsg::Response {
                    id,
                    result: Err(BridgeErrorInfo::disconnected("Connection closed")),
                },
            );
            return;
        }

        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let payload = json!({
            "request_id": id,
            "method": method,
            "params": params,
        });
        let line = match serde_json::to_string(&payload) {
            Ok(line) => line,
            Err(err) => {
                cb(Err(BridgeErrorInfo::protocol(format!(
                    "Cannot encode request: {err}"
                ))));
                return;
            }
        };

        self.runtime.pending.borrow_mut().insert(
            id,
            Box::new(move |raw_result| {
                let mapped: Result<T, BridgeErrorInfo> = raw_result.and_then(|val| {
                    serde_json::from_value(val)
                        .map_err(|e| BridgeErrorInfo::protocol(format!("Invalid response: {e}")))
                });
                cb(mapped);
            }),
        );

        let send_ok = match self.inner.writer_tx.lock() {
            Ok(guard) => match guard.as_ref() {
                Some(tx) => tx.send(line).is_ok(),
                None => false,
            },
            Err(_) => false,
        };
        if !send_ok {
            let pending_cb = self.runtime.pending.borrow_mut().remove(&id);
            if let Some(pending_cb) = pending_cb {
                pending_cb(Err(BridgeErrorInfo::disconnected("Connection closed")));
            }
        }
    }

    pub fn close(&self) {
        self.inner.shutdown();
        self.runtime.drain_pending_with_error("Connection closed");
    }
}

impl Drop for BridgeClient {
    fn drop(&mut self) {
        ACTIVE_CLIENTS.with(|map| {
            map.borrow_mut().remove(&self.client_id);
        });
        self.inner.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{
        FoldersResponse, ItemDetail, ItemDetails, MoveResult, RenameResult, SaveResult,
        SearchResponse,
    };
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    static MAIN_CTX_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn run_until<F: Fn() -> bool>(done: F) {
        let ctx = glib::MainContext::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !done() && std::time::Instant::now() < deadline {
            ctx.iteration(false);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(done(), "Timed out waiting for async bridge callback");
    }

    #[test]
    fn mock_process_routes_responses_events_and_disconnects() {
        let _guard = MAIN_CTX_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let script = r#"
echo '{"type":"event","event":"changed","timestamp":1}'
echo 'not-json-line'
while IFS= read -r line; do
  case "$line" in
    *'"method":"ping"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"request_id":\([0-9]*\).*/\1/p')
      echo "{\"type\":\"response\",\"request_id\":$id,\"ok\":true,\"result\":{\"version\":\"1.7.0\",\"max_content\":1048576}}"
      ;;
    *'"method":"boom"'*)
      echo "simulated stderr failure" >&2
      exit 42
      ;;
  esac
done
"#;
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]);

        let events = Rc::new(RefCell::new(Vec::<BridgeEvent>::new()));
        let events_cb = Rc::clone(&events);
        let client = BridgeClient::spawn_with_command(
            cmd,
            Rc::new(move |ev| {
                events_cb.borrow_mut().push(ev);
            }),
        )
        .unwrap();

        run_until(|| {
            let list = events.borrow();
            list.iter().any(|e| matches!(e, BridgeEvent::Changed))
                && list.iter().any(|e| matches!(e, BridgeEvent::Connected(_)))
        });

        let err_seen = Rc::new(RefCell::new(None::<BridgeErrorInfo>));
        let err_cb = Rc::clone(&err_seen);
        client.call::<Value, _>("boom", json!({}), move |res| {
            *err_cb.borrow_mut() = res.err();
        });

        run_until(|| {
            events
                .borrow()
                .iter()
                .any(|e| matches!(e, BridgeEvent::Disconnected(_)))
        });
        let disconnected_msg = events
            .borrow()
            .iter()
            .find_map(|e| match e {
                BridgeEvent::Disconnected(msg) => Some(msg.clone()),
                _ => None,
            })
            .unwrap();
        assert!(
            disconnected_msg.contains("simulated stderr failure")
                || disconnected_msg.contains("42")
                || disconnected_msg.contains("lost"),
            "unexpected disconnect message: {disconnected_msg}"
        );
        // Clean up any pending requests on disconnect handling.
        client.close();
        assert!(err_seen.borrow().is_some());
    }

    fn locate_built_daemon() -> Option<PathBuf> {
        if let Ok(exe) = std::env::current_exe() {
            for ancestor in exe.ancestors().skip(1).take(6) {
                let candidate = ancestor.join("gnome-clip-notes");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for rel in [
            "target/debug/gnome-clip-notes",
            "target/release/gnome-clip-notes",
        ] {
            let candidate = manifest_dir.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }

    #[test]
    fn real_isolated_bridge_roundtrip() {
        let _guard = MAIN_CTX_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let daemon = locate_built_daemon()
            .expect("gnome-clip-notes binary not found; run `cargo build --locked` before tests");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_root = std::env::temp_dir().join(format!(
            "gcn-client-bridge-test-{}-{nanos}",
            std::process::id()
        ));
        let data_home = temp_root.join("data");
        let config_home = temp_root.join("config");
        std::fs::create_dir_all(&data_home).unwrap();
        std::fs::create_dir_all(&config_home).unwrap();

        let mut cmd = Command::new(&daemon);
        cmd.arg("--bridge")
            .env("XDG_DATA_HOME", &data_home)
            .env("XDG_CONFIG_HOME", &config_home)
            .env_remove("DBUS_SESSION_BUS_ADDRESS");

        let events = Rc::new(RefCell::new(Vec::<BridgeEvent>::new()));
        let events_cb = Rc::clone(&events);
        let client = BridgeClient::spawn_with_command(
            cmd,
            Rc::new(move |ev| {
                events_cb.borrow_mut().push(ev);
            }),
        )
        .unwrap();

        run_until(|| {
            events
                .borrow()
                .iter()
                .any(|e| matches!(e, BridgeEvent::Connected(_)))
        });

        // Create note
        let created = Rc::new(RefCell::new(None::<ItemDetail>));
        let created_cb = Rc::clone(&created);
        client.call::<ItemDetail, _>(
            "create_item",
            json!({"title": "Bridge Test", "content": "Hello remote world"}),
            move |res| *created_cb.borrow_mut() = Some(res.unwrap()),
        );
        run_until(|| created.borrow().is_some());
        let note = created.borrow().clone().unwrap();
        assert_eq!(note.title, "Bridge Test");
        assert_eq!(note.folder_id, 1);

        // List folders
        let folders = Rc::new(RefCell::new(None::<FoldersResponse>));
        let folders_cb = Rc::clone(&folders);
        client.call::<FoldersResponse, _>("list_folders", json!({}), move |res| {
            *folders_cb.borrow_mut() = Some(res.unwrap())
        });
        run_until(|| folders.borrow().is_some());
        assert!(folders
            .borrow()
            .as_ref()
            .unwrap()
            .folders
            .iter()
            .any(|f| f.id == 1));

        // Search
        let search = Rc::new(RefCell::new(None::<SearchResponse>));
        let search_cb = Rc::clone(&search);
        client.call::<SearchResponse, _>(
            "search_items",
            json!({"query": "remote", "include_history": false}),
            move |res| *search_cb.borrow_mut() = Some(res.unwrap()),
        );
        run_until(|| search.borrow().is_some());
        assert_eq!(search.borrow().as_ref().unwrap().items.len(), 1);

        // Read & Details
        let details = Rc::new(RefCell::new(None::<ItemDetails>));
        let details_cb = Rc::clone(&details);
        client.call::<ItemDetails, _>("read_item_details", json!({"id": note.id}), move |res| {
            *details_cb.borrow_mut() = Some(res.unwrap())
        });
        run_until(|| details.borrow().is_some());
        assert_eq!(details.borrow().as_ref().unwrap().word_count, 3);

        // Save
        let saved = Rc::new(RefCell::new(None::<SaveResult>));
        let saved_cb = Rc::clone(&saved);
        client.call::<SaveResult, _>(
            "save_item",
            json!({
                "id": note.id,
                "content": "Updated body",
                "expected_revision": note.revision,
            }),
            move |res| *saved_cb.borrow_mut() = Some(res.unwrap()),
        );
        run_until(|| saved.borrow().is_some());
        let saved_res = saved.borrow().clone().unwrap();
        assert_ne!(saved_res.revision, note.revision);

        // Stale revision produces CONFLICT
        let conflict = Rc::new(RefCell::new(None::<BridgeErrorInfo>));
        let conflict_cb = Rc::clone(&conflict);
        client.call::<SaveResult, _>(
            "save_item",
            json!({
                "id": note.id,
                "content": "Conflicting body",
                "expected_revision": note.revision,
            }),
            move |res| *conflict_cb.borrow_mut() = Some(res.unwrap_err()),
        );
        run_until(|| conflict.borrow().is_some());
        let conflict_details = conflict.borrow().as_ref().unwrap().conflict().unwrap();
        assert_eq!(conflict_details.current_revision, saved_res.revision);
        assert_eq!(conflict_details.content, "Updated body");

        // Rename
        let renamed = Rc::new(RefCell::new(None::<RenameResult>));
        let renamed_cb = Rc::clone(&renamed);
        client.call::<RenameResult, _>(
            "rename_item",
            json!({
                "id": note.id,
                "title": "Bridge Renamed",
                "expected_revision": saved_res.revision,
            }),
            move |res| *renamed_cb.borrow_mut() = Some(res.unwrap()),
        );
        run_until(|| renamed.borrow().is_some());
        let rename_res = renamed.borrow().clone().unwrap();
        assert_eq!(rename_res.title, "Bridge Renamed");

        // Move to Notes (id=1) succeeds and returns updated revision
        let moved = Rc::new(RefCell::new(None::<MoveResult>));
        let moved_cb = Rc::clone(&moved);
        client.call::<MoveResult, _>(
            "move_item",
            json!({
                "id": note.id,
                "folder_id": 1,
                "expected_revision": rename_res.revision,
            }),
            move |res| *moved_cb.borrow_mut() = Some(res.unwrap()),
        );
        run_until(|| moved.borrow().is_some());
        assert_eq!(moved.borrow().as_ref().unwrap().folder_id, 1);

        client.close();
        drop(client);
        let _ = std::fs::remove_dir_all(&temp_root);
    }
}
