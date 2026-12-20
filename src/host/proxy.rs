//! JSON lines over GIZLET_HOST_SOCK. A blocking reader keeps idle frames cheap and
//! receives handoffs even while there are no requests in progress.

use super::{Availability, Hello, HostError};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(8);
const LINE_MAX: u64 = 256 << 10;

pub(super) struct Proxy {
    stream: UnixStream,
    incoming: Receiver<Value>,
    request_id: u64,
    exiting: bool,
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
                    if message["type"] == "event" && !handoff(&message) {
                        continue;
                    }
                    if tx.send(message).is_err() {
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
        };
        let hello = Hello::parse(proxy.receive(TIMEOUT)?)?;
        Ok((proxy, hello))
    }

    fn receive(&mut self, wait: Duration) -> Result<Value, String> {
        let message = self
            .incoming
            .recv_timeout(wait)
            .map_err(|e| format!("Gizlet host: {e}"))?;
        if handoff(&message) {
            self.exiting = true;
            return Err("Session handoff".into());
        }
        Ok(message)
    }

    pub(super) fn should_exit(&mut self) -> bool {
        while !self.exiting {
            match self.incoming.try_recv() {
                Ok(message) => self.exiting = handoff(&message),
                Err(TryRecvError::Disconnected) => self.exiting = true,
                Err(TryRecvError::Empty) => break,
            }
        }
        self.exiting
    }

    pub(super) fn call(&mut self, method: &str, params: Value) -> Result<Value, HostError> {
        if self.should_exit() {
            return Err(HostError::Other("Gizlet session ended".into()));
        }
        self.request_id += 1;
        let request = json!({ "id": self.request_id, "method": method, "params": params });
        writeln!(self.stream, "{request}").map_err(|e| e.to_string())?;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let wait = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| format!("{method} timed out"))?;
            let mut message = self.receive(wait)?;
            if message["id"] != self.request_id {
                continue;
            }
            if message["ok"] == true {
                return Ok(message["result"].take());
            }
            let code = message["error"]["code"]
                .as_str()
                .unwrap_or("request failed");
            // Media can disappear between apps.get and the final handoff.
            let reason = message["error"]["message"].as_str().unwrap_or_default();
            return Err(match code {
                "assets_missing" => HostError::Blocked(Availability::MissingRom),
                "assets_offline" => HostError::Blocked(Availability::Offline),
                _ => HostError::Other(format!("{method}: {code} {reason}")),
            });
        }
    }
}

fn handoff(message: &Value) -> bool {
    message["type"] == "event" && message["event"] == "session.handoff"
}

impl Drop for Proxy {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
