# 01 Decisions

Decisions agreed with the project owner on 2026-12-17. Changing one needs the owner's approval, and the doc that depends on it has to be updated at the same time.

## Scope

| # | Topic | Decision |
|---|---|---|
| G1 | What the GUI covers | The client only. Server administration (`vpnserverctl`) stays on the command line |
| G2 | Platform | Linux desktops only (X11 and Wayland), the same distributions the core supports |
| G3 | One client | The GUI controls the one client of the machine, at the default paths. No profile list, no second server |

## Technology

| # | Topic | Decision |
|---|---|---|
| G4 | App framework | Tauri 2: a Rust backend and a web frontend in the system WebKitGTK webview |
| G5 | Frontend | React 19 with TypeScript, built with Vite. Chosen over Svelte and vanilla TS: inside Tauri the runtime cost difference is negligible (~60 KB gzipped vs ~3–10 KB, loaded from disk, next to a ~100 MB webview), so familiarity won |
| G6 | Frontend state | React context with `useReducer`. No extra state library: the state is one status record, one settings record and an event list |
| G7 | Styling | Plain CSS with custom properties (the tokens in `04` §6), one CSS module per component. No CSS framework |
| G20 | Dependencies | As few as possible, and only popular, well-maintained ones. The owner decides on any less-known one before it is added (2026-12-17). npm, not pnpm |
| G21 | Crate layout | Cargo workspace: `crates/gui-core` (logic, no Tauri, tests without WebKit) and `src-tauri` (the app) |
| G22 | Shared types | Hand-written TS types, checked against Rust by shared JSON fixtures. `ts-rs` dropped (owner, 2026-12-17) |

## How the GUI talks to the client

| # | Topic | Decision |
|---|---|---|
| G8 | Control channel | The backend runs the `vpnctl` binary. It never opens the control socket itself. The GUI depends only on vpnctl's documented arguments, output and exit codes (`03` §3) |
| G9 | Events | One long-lived `vpnctl watch` child while the client runs. It is restarted when the client restarts |
| G10 | Status | `vpnctl status` is polled: every 1 s while the window is visible, every 5 s while only the tray shows, and at once after any event |
| G11 | Socket access | The control socket becomes `0660`, owned by group `vpnusers` (core change CC1). Members run vpnctl without sudo. The GUI never asks for a password for status, settings, disconnect or the fingerprint answer |
| G12 | Start and stop | Connect starts `vpn-client.service` through systemd's D-Bus API. A polkit rule lets `vpnusers` start and stop that unit only (core change CC2). Disconnect runs `vpnctl disconnect`; the unit then stops by itself (exit 0). `StopUnit` is the fallback when the socket can't be reached |
| G13 | Bundle import | `pkexec vpnctl import <bundle> [--force]`. This is the only action that asks for an admin password |
| G14 | Privileges of the GUI | The GUI never runs as root and holds no key material. It never reads `client_key` |

## Look and behaviour

| # | Topic | Decision |
|---|---|---|
| G15 | Layout | Layout A: a compact 400 × 700 window opened from a tray icon, with a status screen and tabs for Settings, Events and Import (`04`) |
| G16 | Tray | The tray icon shows the GUI state (off, connecting, connected, reconnecting, attention). Its menu has Open, Connect/Disconnect and Quit, since Tauri gets no tray click events on Linux |
| G17 | Closing the window | Closing the window hides it. The VPN keeps its state. Quit in the tray menu ends the GUI, not the VPN |
| G18 | Theme | Dark by default, a light theme following the desktop's `prefers-color-scheme` |
| G19 | Settings that need a restart | `server.*`, `paths.*`, `tunnel.tun_offload` and `tunnel.udp_offload` are shown read-only, with a note that they need an edit of `client.conf` and a restart |

## Deferred

| Item | Status |
|---|---|
| Server admin GUI | Deferred (G1) |
| Several profiles or servers | Deferred (G3) |
| Making a key without a bundle (`vpnctl keygen`) in the GUI | Deferred. The bundle is the normal way (core S14) |
| Byte counters and uptime | Need a core change to `status`. Until then the GUI shows packets and derives "connected for" from events (A-003) |
| Translations | Deferred. Strings are kept in one file so they can be added later |
