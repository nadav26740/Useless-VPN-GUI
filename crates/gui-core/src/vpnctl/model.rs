//! The typed values that `vpnctl` reports about the client (SRD `03` §3).

use serde::{Deserialize, Serialize};

/// The client's own state, as `vpnctl status` and `state` events name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClientState {
    Startup,
    Connecting,
    NetworkSetup,
    Running,
    Reconnecting,
    Terminating,
}

impl ClientState {
    /// Reads a state from its wire name, such as `RUNNING`.
    ///
    /// # Arguments
    /// * `name` - The state name exactly as the client prints it.
    ///
    /// # Returns
    /// The matching state, or `None` when the name is not a known state.
    ///
    /// # Errors
    /// None: an unknown name gives `None` instead of failing.
    #[must_use]
    pub fn from_wire(name: &str) -> Option<Self> {
        match name {
            "STARTUP" => Some(Self::Startup),
            "CONNECTING" => Some(Self::Connecting),
            "NETWORK_SETUP" => Some(Self::NetworkSetup),
            "RUNNING" => Some(Self::Running),
            "RECONNECTING" => Some(Self::Reconnecting),
            "TERMINATING" => Some(Self::Terminating),
            _ => None,
        }
    }
}

/// The path the tunnel's data takes to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Tcp,
    Udp,
}

impl Transport {
    /// Reads a transport from its wire name, `tcp` or `udp`.
    ///
    /// # Arguments
    /// * `name` - The transport name exactly as the client prints it.
    ///
    /// # Returns
    /// The matching transport, or `None` for any other text, `none` included.
    ///
    /// # Errors
    /// None: an unknown name gives `None` instead of failing.
    #[must_use]
    pub fn from_wire(name: &str) -> Option<Self> {
        match name {
            "tcp" => Some(Self::Tcp),
            "udp" => Some(Self::Udp),
            _ => None,
        }
    }
}

/// One answer of `vpnctl status`: every field the client reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientStatus {
    pub state: ClientState,
    /// `None` while no transport is up (`transport=none`).
    pub transport: Option<Transport>,
    /// Tunnel IPv4 address with prefix, such as `10.8.0.2/24`, or `None` before one is assigned.
    pub tun_ip: Option<String>,
    /// Tunnel IPv6 address with prefix, or `None` when the server gave none.
    pub tun_ip6: Option<String>,
    pub server: String,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub dropped: u64,
    pub reconnects: u64,
}

/// One line printed by `vpnctl watch`, without its `EVENT ` prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClientEvent {
    State {
        state: ClientState,
    },
    Fingerprint {
        server: String,
        fingerprint: String,
    },
    Transport {
        transport: Transport,
        reason: String,
    },
    SettingApplied {
        key: String,
    },
    SettingRejected {
        key: String,
        reason: String,
    },
    Reconnect {
        delay_ms: u64,
        reason: String,
    },
    /// A line the GUI doesn't know. It is shown as is, never treated as an error.
    Unknown {
        line: String,
    },
}

/// The result of a successful `vpnctl import`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imported {
    /// The user name written in the bundle.
    pub name: String,
    /// The folder the bundle was installed into.
    pub dir: String,
}
