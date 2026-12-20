//! JSON lines over GIZLET_HOST_SOCK. A blocking reader keeps idle frames cheap and
//! receives handoffs even while there are no requests in progress.

use super::{Availability, DeviceStatus, Hello, HostError};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(8);
const LINE_MAX: u64 = 256 << 10;

enum Incoming {
    Reply(Value),
    Status(DeviceStatus),
    Handoff,
}

enum StatusRead {
    Off,
    Ready,
    Pending { id: u64, changed: bool },
    Live,
}

fn denied(reply: &Value) -> bool {
    matches!(
        reply["error"]["code"].as_str(),
        Some("permission_denied" | "kids_mode_blocked")
    )
}

fn snapshot(data: &Value) -> DeviceStatus {
    let battery = &data["battery"];
    DeviceStatus {
        percent: battery["percent"]
            .as_u64()
            .filter(|&p| p <= 100)
            .map(|p| p as u8),
        charging: battery["charging"] == true,
        online: data["network"]["online"].as_bool(),
        ..DeviceStatus::default()
    }
}

pub(super) struct Proxy {
    stream: UnixStream,
    incoming: Receiver<Incoming>,
    request_id: u64,
    exiting: bool,
    system_open: bool,
    status_read: StatusRead,
    pub(super) status: DeviceStatus,
}

impl Proxy {
    pub(super) fn connect(stream: UnixStream) -> Result<(Self, Hello), String> {
        stream
            .set_write_timeout(Some(TIMEOUT))
            .map_err(|e| e.to_string())?;
        let mut input = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let (tx, incoming) = mpsc::sync_channel(4);
        std::thread::Builder::new()
            .name("gizlet-host".into())
            .spawn(move || {
                let mut bytes = Vec::new();
                loop {
                    bytes.clear();
                    if (&mut input)
                        .take(LINE_MAX)
                        .read_until(b'\n', &mut bytes)
                        .is_err()
                        || bytes.last() != Some(&b'\n')
                    {
                        break;
                    }
                    let Ok(message) = serde_json::from_slice::<Value>(&bytes) else {
                        break;
                    };
                    let incoming = if message["type"] == "event" {
                        match message["event"].as_str() {
                            Some("session.handoff") => Incoming::Handoff,
                            Some("status.changed") => Incoming::Status(snapshot(&message["data"])),
                            _ => continue,
                        }
                    } else {
                        Incoming::Reply(message)
                    };
                    if tx.send(incoming).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let mut proxy = Self {
            stream,
            incoming,
            request_id: 0,
            exiting: false,
            system_open: false,
            status_read: StatusRead::Off,
            status: DeviceStatus::default(),
        };
        let hello = Hello::parse(proxy.receive("hello")?)?;
        proxy.system_open = hello.has("system.open");
        if hello.has("status.read") {
            proxy.status_read = StatusRead::Ready;
        }
        Ok((proxy, hello))
    }

    pub(super) fn can_open(&self) -> bool {
        self.system_open && !self.exiting
    }

    // status.get can wait for the media service. Never wait for its reply on a frame.
    pub(super) fn read_status(&mut self) {
        if matches!(self.status_read, StatusRead::Ready) {
            self.status_read = match self.request("status.get", json!({})) {
                Ok(id) => StatusRead::Pending { id, changed: false },
                Err(_) => {
                    self.status = DeviceStatus::default();
                    StatusRead::Off
                }
            };
        }
    }

    // Use one ordered queue for frames and blocking calls. Only ordinary RPC
    // replies get passed through, even when a status reply arrives mid-call.
    fn dispatch(&mut self, message: Incoming) -> Option<Value> {
        match message {
            Incoming::Handoff => self.exiting = true,
            Incoming::Status(status) => {
                if !matches!(self.status_read, StatusRead::Off) {
                    self.status = status;
                    if let StatusRead::Pending { changed, .. } = &mut self.status_read {
                        *changed = true;
                    }
                }
            }
            Incoming::Reply(reply) => {
                if let StatusRead::Pending { id, changed } = self.status_read
                    && reply["id"] == id
                {
                    if denied(&reply) {
                        self.status = DeviceStatus::default();
                        self.status_read = StatusRead::Off;
                    } else {
                        // Keep listening after transient errors. An event can also
                        // be newer than the snapshot while the media service waits.
                        if reply["ok"] == true && !changed {
                            self.status = snapshot(&reply["result"]);
                        }
                        self.status_read = StatusRead::Live;
                    }
                } else {
                    return Some(reply);
                }
            }
        }
        None
    }

    fn receive(&mut self, method: &str) -> Result<Value, String> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let wait = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| format!("{method} timed out"))?;
            let message = self
                .incoming
                .recv_timeout(wait)
                .map_err(|e| format!("Gizlet host: {e}"))?;
            if let Some(reply) = self.dispatch(message)
                && (self.request_id == 0 || reply["id"] == self.request_id)
            {
                return Ok(reply);
            }
            if self.exiting {
                return Err("Session handoff".into());
            }
        }
    }

    pub(super) fn should_exit(&mut self) -> bool {
        while !self.exiting {
            match self.incoming.try_recv() {
                Ok(message) => {
                    self.dispatch(message);
                }
                Err(TryRecvError::Disconnected) => self.exiting = true,
                Err(TryRecvError::Empty) => break,
            }
        }
        self.exiting
    }

    fn request(&mut self, method: &str, params: Value) -> Result<u64, HostError> {
        if self.should_exit() {
            return Err(HostError::Other("Gizlet session ended".into()));
        }
        self.request_id += 1;
        let request = json!({ "id": self.request_id, "method": method, "params": params });
        writeln!(self.stream, "{request}").map_err(|e| e.to_string())?;
        Ok(self.request_id)
    }

    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value, HostError> {
        self.request(method, params)?;
        let mut message = self.receive(method)?;
        if message["ok"] == true {
            return Ok(message["result"].take());
        }
        let code = message["error"]["code"]
            .as_str()
            .unwrap_or("request failed");
        if method == "system.open" && denied(&message) {
            self.system_open = false;
        }
        // Media can disappear between apps.get and the final handoff.
        let reason = message["error"]["message"].as_str().unwrap_or_default();
        Err(match code {
            "assets_missing" => HostError::Blocked(Availability::MissingRom),
            "assets_offline" => HostError::Blocked(Availability::Offline),
            _ => HostError::Other(format!("{method}: {code} {reason}")),
        })
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
