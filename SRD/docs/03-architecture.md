# 03 Architecture

## 1. Processes

| Process | Runs as | Lifetime | Role |
|---|---|---|---|
| `useless-vpn-gui` (Rust, Tauri main) | desktop user | user session | Backend: runs vpnctl, talks to systemd, owns the GUI state, drives the tray |
| WebKitGTK web process | desktop user | while the app runs | Frontend: React, renders the window |
| `vpnctl watch` | desktop user | while the unit is active | One child, streams events (G9) |
| `vpnctl status / get / set / disconnect / fingerprint` | desktop user | one call | Short-lived children |
| `pkexec vpnctl import` | root (through polkit) | one call | The only privileged child (G13) |
| `vpn-client` | root, under systemd | its own | Not part of the GUI. Started and stopped through D-Bus |

The backend is the single source of truth for the GUI state. The frontend only renders what the backend sends and calls backend commands. It never runs a process itself.

## 2. Backend modules

A Cargo workspace with two crates (G21), one module per job (SOLID: each one has one reason to change, and the others see only its trait). `crates/gui-core` holds `vpnctl`, `settings`, `state` and the shared types, with no Tauri dependency. `src-tauri` holds the rest and the real trait implementations.

| Module | Trait | Does |
|---|---|---|
| `vpnctl::Runner` | `Vpnctl` | Runs one vpnctl command with a 5 s timeout (30 s for `set tunnel.udp_enabled`, which waits for the UDP switch). Returns the parsed reply or a `VpnctlError` |
| `vpnctl::parse` | (pure functions) | Turns vpnctl stdout, stderr and the exit code into typed values (§3). No I/O |
| `watch::EventWatcher` | `EventSource` | Owns the `vpnctl watch` child, reads its lines, parses them into `ClientEvent`, restarts it with backoff ([REQ-047]) |
| `poll::StatusPoller` | – | Runs `status` on the timer of G10, computes packets per second |
| `service::ServiceControl` | `Service` | systemd over D-Bus (`zbus`): start, stop, unit properties, `PropertiesChanged` stream |
| `journal::LastError` | `ErrorSource` | Reads the last error lines of the unit from the journal, if allowed |
| `import::BundleImporter` | `Importer` | Checks the bundle header, runs `pkexec vpnctl import`, maps the result |
| `settings::Catalog` | – | The table of keys from `04` §4: type, range, editable or not, and the local check |
| `state::Machine` | – | The GUI state machine (§4). Takes inputs from all of the above and emits `GuiSnapshot` |
| `tray::Tray` | – | Icon and menu from the current `GuiSnapshot` |
| `commands` | – | The Tauri commands of §5. Thin: validate the input, call a module, return |

Traits exist so the tests can swap vpnctl and D-Bus for fakes (`06` §5).

## 3. The vpnctl output contract

What the GUI parses. Taken from `cli/vpnctl/control.cpp` and `cli/common/line_client.cpp` in the core at the time of writing. If the core changes any of it, this table and `vpnctl::parse` change in the same release (A-002).

### Exit codes

| Code | Meaning | GUI handling |
|---|---|---|
| 0 | `OK` reply | Parse stdout |
| 1 | `ERR` reply. stderr is `vpnctl: <code> [text]` | `VpnctlError::Refused { code, text }` |
| 2 | Can't reach the socket, or bad usage. stderr is `vpnctl: can't connect to <path>: <strerror>` | `Permission denied` → `NoAccess` ([REQ-015]); `No such file or directory` or `Connection refused` → `NotRunning`; anything else → `Broken` ([REQ-014]) |

### Commands

| Call | stdout on success | Parsed into |
|---|---|---|
| `vpnctl status` | One `key=value` per line: `state`, `transport`, `tun_ip`, `tun_ip6`, `server`, `rx_packets`, `tx_packets`, `dropped`, `reconnects` | `ClientStatus`. A missing key or a non-number counter is `Broken`. Unknown extra keys are kept and ignored, so a later core may add `rx_bytes` (A-003) |
| `vpnctl get <key>` | `<key>=<value>` | `(key, value)`. The key must equal the one asked |
| `vpnctl set <key> <value>` | nothing | `()` |
| `vpnctl disconnect` | nothing | `()` |
| `vpnctl fingerprint accept\|reject` | nothing | `()`. `ERR no_pending_fingerprint` → [REQ-020] |
| `vpnctl watch` | One event per line, without the `EVENT ` prefix, until the client closes the socket | `ClientEvent` (below) |
| `pkexec vpnctl import <path> [--force]` | `imported <name> into <dir>` | `Imported { name, dir }`. Exit 126/127 → `Cancelled` ([REQ-037]) |

### Events from `vpnctl watch`

| Line | `ClientEvent` |
|---|---|
| `state <STATE>` | `State(ClientState)` |
| `fingerprint <ip> SHA256:<b64>` | `Fingerprint { server, fp }` |
| `transport <tcp\|udp> <reason>` | `Transport { kind, reason }` |
| `setting <key> applied` | `SettingApplied { key }` |
| `setting <key> rejected <reason>` | `SettingRejected { key, reason }` |
| `reconnect <delay_ms> <reason>` | `Reconnect { delay_ms, reason }` |
| anything else | `Unknown(line)`: shown in Events as is, never an error |

## 4. GUI state machine

The GUI state combines the unit state (D-Bus), the client state (`status` and `state` events) and the pending questions.

| GUI state | Entered when | Tray icon | Main action |
|---|---|---|---|
| `OFF` | Unit inactive and the last run ended with exit 0, or never ran | off | Connect |
| `STARTING` | User pressed Connect, unit activating, socket not up yet | connecting | (disabled) |
| `STARTUP`, `CONNECTING`, `NETWORK_SETUP` | Client reports it | connecting | Disconnect |
| `RUNNING` | Client reports it | connected | Disconnect |
| `RECONNECTING` | Client reports it | reconnecting | Disconnect |
| `FINGERPRINT` | `fingerprint` event, until answered or the client leaves `CONNECTING` | attention | They match / Reject |
| `TERMINATING` | Client reports it, or the user pressed Disconnect | connecting | (disabled) |
| `FAILED` | Unit stopped with exit ≠ 0 or `Result` ≠ `success` | attention | Connect again, with the reason shown |

```
OFF ──Connect──► STARTING ──socket up──► STARTUP ─► CONNECTING ─► NETWORK_SETUP ─► RUNNING
                     │                                 │  ▲                            │  ▲
                     │                     fingerprint ▼  │ accept                     ▼  │
                     │                            FINGERPRINT                     RECONNECTING
                     │                                 │ reject
  any ──Disconnect──► TERMINATING ──unit inactive, exit 0──► OFF
  any ──unit inactive, exit ≠ 0──► FAILED ──Connect──► STARTING
```

Rules:
- D-Bus wins over vpnctl about whether the client runs. vpnctl `NotRunning` while the unit is `active` means the socket isn't up yet (stay in `STARTING` for up to 10 s, then `FAILED` with "socket did not appear").
- `FAILED` is kept until the next Connect, so the reason stays visible after the window was hidden.
- A client started outside the GUI is picked up from `PropertiesChanged` ([NFR-014]).
- After Connect, a stopped-unit report whose `StateChangeTimestamp` is older than the Connect is the previous run's state and is ignored. A newer one is a real failure and shows at once, not after the start timeout.
- The machine keeps facts (unit, client status, pending question, failure) and derives the GUI state from them on every read, so no transition can leave a stale state behind (`gui-core/src/state.rs`).

## 5. Tauri commands and events (frontend ⇄ backend)

Only these are exposed (Tauri capability file, [NFR-009]).

### Commands (frontend → backend)

| Command | Arguments | Returns |
|---|---|---|
| `get_snapshot` | – | `GuiSnapshot` |
| `connect` | – | `()` or `GuiError` |
| `disconnect` | – | `()` or `GuiError` |
| `force_stop` | – | `()` or `GuiError` |
| `answer_fingerprint` | `accept: bool` | `()` or `GuiError` |
| `get_settings` | – | `Setting[]` (key, value, editable, source: live or file) |
| `set_setting` | `key: string, value: string` | `()` or `GuiError` |
| `pick_bundle` | – | `BundlePreview { path, name, server }` or `null` (native file dialog in the backend) |
| `import_bundle` | `path: string, force: bool` | `ImportResult` |
| `delete_bundle_file` | `path: string` (must equal the last imported path) | `()` or `GuiError` |
| `get_events` | – | `EventEntry[]` |
| `set_autostart` | `on: bool` | `()` |

### Events (backend → frontend)

| Event | Payload | When |
|---|---|---|
| `snapshot` | `GuiSnapshot` | Every change of the GUI state, status or rates |
| `client_event` | `EventEntry` | Every watch line |
| `fingerprint` | `{ server, fp }` | A fingerprint question (also raises the window) |

`GuiSnapshot` = `{ gui_state, client: ClientStatus | null, rates: { rx_pps, tx_pps } | null, running_since: string | null, failure: { title, detail, hint } | null, config_present: bool }`.

The types are defined in Rust with `serde` (`gui-core/src/types.rs`) and written by hand in TypeScript (`src/api/types.ts`). Shared JSON fixtures keep the two halves from drifting (G22, `06` §5).
