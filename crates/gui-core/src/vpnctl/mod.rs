//! Everything the GUI knows about the `vpnctl` command: its exit codes, its output
//! and the values parsed from it (SRD `03` §3).

pub mod exit;
pub mod model;
pub mod parse;

pub use exit::{successful_stdout, RawOutput, VpnctlError};
pub use model::{ClientEvent, ClientState, ClientStatus, Imported, Transport};
pub use parse::{parse_event, parse_get, parse_import, parse_status, ParseError};
