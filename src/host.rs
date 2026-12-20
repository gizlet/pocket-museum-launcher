//! Gizlet OS owns the list of allowed apps and launches them under their own IDs.
//! Package metadata can refine a listed app but never add one to the collection.

mod archive;
mod library;
mod proxy;
#[cfg(test)]
mod tests;

use crate::catalog::{Availability, Game, Launch, Platform};
use library::Library;
use proxy::Proxy;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::env;
use std::os::unix::net::UnixStream;
use std::process::Command;

const MODE: &str = "--mode=hd2d-dynamic";
const SETUP: &str = "Enable apps.read and apps.launch in Permissions or set Pocket Museum as Home";
const UNAVAILABLE: &str = "This RAG game is no longer available";

#[derive(Debug)]
pub enum HostError {
    Blocked(Availability),
    Other(String),
}

impl From<String> for HostError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blocked(status) => write!(f, "Game unavailable ({status:?})"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

pub enum Handoff {
    Exit,
    Secondary {
        id: String,
        platform: Platform,
        choice: Launch,
    },
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    App,
    Launcher,
    Preview,
}

#[derive(Deserialize)]
struct Hello {
    #[serde(rename = "type")]
    kind: String,
    version: u32,
    mode: Mode,
    capabilities: Vec<String>,
    kids_mode: bool,
    #[serde(default)]
    profile: Value,
    #[serde(default)]
    return_context: Value,
}

impl Hello {
    fn parse(message: Value) -> Result<Self, String> {
        let hello: Self =
            serde_json::from_value(message).map_err(|e| format!("host hello: {e}"))?;
        if hello.kind != "hello" || hello.version != 1 {
            return Err("Unsupported Gizlet host protocol".into());
        }
        Ok(hello)
    }

    fn has(&self, permission: &str) -> bool {
        self.capabilities.iter().any(|c| c == permission)
    }
}

enum Connection {
    Socket(Proxy),
    Secondary,
}

pub struct Host {
    connection: Connection,
    hello: Hello,
    library: Library,
    listed: HashMap<String, Platform>,
}

impl Host {
    pub fn connect() -> Result<Self, String> {
        let (connection, hello) = if let Some(path) = env::var_os("GIZLET_HOST_SOCK") {
            // A missing grant, failed handshake or broken socket must never switch to the CLI.
            let stream = UnixStream::connect(path).map_err(|e| format!("Gizlet host: {e}"))?;
            let (proxy, hello) = Proxy::connect(stream)?;
            (Connection::Socket(proxy), hello)
        } else {
            (Connection::Secondary, secondary_hello()?)
        };
        Ok(Self::new(connection, hello))
    }

    fn new(connection: Connection, hello: Hello) -> Self {
        let library = Library::new(hello.profile["language"].as_str());
        Self {
            connection,
            hello,
            library,
            listed: HashMap::new(),
        }
    }

    pub fn preview(&self) -> bool {
        self.hello.mode == Mode::Preview
    }

    pub fn can_launch(&self) -> bool {
        !self.preview()
            && (matches!(self.connection, Connection::Secondary)
                || (self.hello.has("apps.read") && self.hello.has("apps.launch")))
    }

    pub fn returned_id(&self) -> Option<&str> {
        self.hello.return_context["app_id"]
            .as_str()
            .filter(|id| library::valid_id(id))
    }

    pub fn should_exit(&mut self) -> bool {
        match &mut self.connection {
            Connection::Socket(proxy) => proxy.should_exit(),
            Connection::Secondary => false,
        }
    }

    pub fn games(&mut self) -> Result<Vec<Game>, String> {
        self.listed.clear();
        let rows = match &mut self.connection {
            Connection::Socket(proxy) => {
                if !self.hello.has("apps.read") {
                    return Err(SETUP.into());
                }
                let mut reply = proxy
                    .call("apps.list", json!({}))
                    .map_err(|e| e.to_string())?;
                let Some(Value::Array(rows)) = reply.get_mut("apps").map(Value::take) else {
                    return Err("Invalid apps.list response".into());
                };
                rows
            }
            Connection::Secondary => secondary_rows(&cli_output(&["list"])?),
        };
        let mut games = Vec::new();
        for row in rows {
            if let Some(game) = self.library.game(&row, games.len() + 1)
                && !self.listed.contains_key(&game.id)
            {
                self.listed.insert(game.id.clone(), game.platform);
                games.push(game);
            }
        }
        Ok(games)
    }

    /// Re-read one approved game. Binding a ROM, pulling a card or replacing a
    /// package can change readiness without changing the game ID or version.
    pub fn check(&mut self, game: &Game) -> Result<Availability, HostError> {
        if !self.can_launch() {
            return Err(HostError::Other(SETUP.into()));
        }
        if self.listed.get(&game.id) != Some(&game.platform) {
            return Err(HostError::Other(UNAVAILABLE.into()));
        }
        let current = match &mut self.connection {
            Connection::Socket(proxy) => {
                let mut reply = proxy.call("apps.get", json!({ "id": game.id }))?;
                reply.get_mut("app").map(Value::take).unwrap_or_default()
            }
            Connection::Secondary => secondary_rows(&cli_output(&["list"])?)
                .into_iter()
                .find(|row| row["id"] == game.id)
                .ok_or(UNAVAILABLE.to_owned())?,
        };
        if current["id"] != game.id {
            return Err(HostError::Other(UNAVAILABLE.into()));
        }
        self.library
            .game(&current, game.serial)
            .filter(|g| g.platform == game.platform)
            .map(|g| g.availability)
            .ok_or_else(|| HostError::Other(UNAVAILABLE.into()))
    }

    pub fn launch(&mut self, game: &Game, choice: Launch) -> Result<Handoff, HostError> {
        if self.should_exit() {
            return Ok(Handoff::Exit);
        }
        if !choice.accepts(game.availability) {
            return Err(HostError::Blocked(game.availability));
        }
        // A session.handoff may arrive while we wait for either RPC response.
        let result = self.launch_checked(game, choice);
        if result.is_err() && self.should_exit() {
            return Ok(Handoff::Exit);
        }
        result
    }

    fn launch_checked(&mut self, game: &Game, choice: Launch) -> Result<Handoff, HostError> {
        let status = self.check(game)?;
        if !choice.accepts(status) {
            return Err(HostError::Blocked(status));
        }
        let Connection::Socket(proxy) = &mut self.connection else {
            // The caller releases DRM and audio before invoking run_secondary.
            return Ok(Handoff::Secondary {
                id: game.id.clone(),
                platform: game.platform,
                choice,
            });
        };
        let reply = proxy.call("apps.launch", json!({ "id": game.id, "args": [MODE] }))?;
        if reply["handoff"]
            .as_str()
            .is_some_and(|action| action.starts_with("exit_to_"))
        {
            Ok(Handoff::Exit)
        } else {
            Err(HostError::Other("Missing launch handoff".into()))
        }
    }

    pub fn run_secondary(id: &str, platform: Platform, choice: Launch) -> Result<(), String> {
        // Recheck both the active profile and the installed package after closing the window.
        let hello = secondary_hello()?;
        let library = Library::new(hello.profile["language"].as_str());
        if !secondary_rows(&cli_output(&["list"])?).iter().any(|row| {
            row["id"] == id
                && library
                    .game(row, 1)
                    .is_some_and(|g| g.platform == platform && choice.accepts(g.availability))
        }) {
            return Err(UNAVAILABLE.into());
        }
        // `gizlet run ID [ARGS]` supplies the runner separator itself. Stream child logs.
        let status = secondary_command(id)
            .status()
            .map_err(|e| format!("gizlet run: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("gizlet run: {status}"))
        }
    }
}

fn secondary_command(id: &str) -> Command {
    let mut command = Command::new("gizlet");
    command.args(["run", id, MODE]);
    command
}

fn cli_output(args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("gizlet")
        .args(args)
        .output()
        .map_err(|e| format!("gizlet: {e}"))?;
    if !output.status.success() {
        return Err(format!("gizlet {}: {}", args.join(" "), output.status));
    }
    Ok(output.stdout)
}

fn secondary_hello() -> Result<Hello, String> {
    if env::var_os("GIZLET_HOST_SOCK").is_some()
        || env::var_os("GIZLET_BROKER").is_none_or(|v| v.is_empty())
    {
        return Err(SETUP.into());
    }
    // This permission-free query runs through the app broker even without a host socket.
    let bytes = cli_output(&["host", "hello", "--json"])?;
    check_secondary(serde_json::from_slice(&bytes).map_err(|e| format!("gizlet host hello: {e}"))?)
}

fn check_secondary(message: Value) -> Result<Hello, String> {
    let hello = Hello::parse(message)?;
    // Only an unconfigured app gets no socket. The plain `list` command on Gizlet OS
    // 0.28 does not filter child accounts, so those profiles always need apps.list.
    if hello.mode != Mode::App || hello.kids_mode || !hello.capabilities.is_empty() {
        return Err(SETUP.into());
    }
    Ok(hello)
}

fn secondary_rows(stdout: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let (id, version, name) = (fields.next()?, fields.next()?, fields.next()?);
            if !library::valid_id(id) || version.is_empty() || name.is_empty() {
                return None;
            }
            Some(json!({"id": id, "kind": "app", "version": version, "name": name}))
        })
        .collect()
}
