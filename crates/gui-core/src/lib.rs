//! Backend logic of the useless-vpn GUI: everything that can be built and tested
//! without Tauri, `WebKit` or a running client (SRD `06` §1, decision G21).

pub mod conf;
pub mod failure;
pub mod settings;
pub mod state;
pub mod vpnctl;
