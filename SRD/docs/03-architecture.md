# 03 Architecture

## 1. Processes

| Process | Runs as | Lifetime | Role |
|---|---|---|---|
| `useless-vpn-gui` (Rust, Tauri main) | desktop user | user session | Backend: runs the CLI programs, drives the tray |
| WebKitGTK web process | desktop user | while the app runs | Frontend: React, renders the window |
| `vpnctl watch` | desktop user | while the client runs | One child, streams events (G9) |
| `vpnctl status / get / set / disconnect / fingerprint` | desktop user | one call | Short-lived children |
| `pkexec vpn-client -c /etc/vpnclient/client.conf` | root (through polkit) | from Connect until it exits | The VPN client, a child of the GUI. Its output is the Log tab (G12) |
| `pkexec vpnctl import`, `pkexec kill -TERM <pid>`, `pkexec tee client.conf` | root (through polkit) | one call | Import (G13), and stopping a child whose socket isn't up |

The frontend never runs a process. It calls the backend's commands and listens to its events.

## 2. Files

One crate (G21), kept small on purpose (G23).

| File | Does |
|---|---|
| `src-tauri/src/vpnctl.rs` | Runs the CLI programs: vpnctl (5 s timeout, 30 s for `set tunnel.udp_enabled`), mapping exit codes to `VpnctlError`, and `pkexec`, mapping a dismissed password dialog to `refused: cancelled`. Parses `status` and `get` (§3). Unit tests |
| `src-tauri/src/client.rs` | Starts `pkexec vpn-client`, keeps its output (1000 lines), records how it exited and why (the text after `stopped: `, or its last line). Finds any other running `vpn-client` in `/proc`, so Connect never starts a second one. Unit tests |
| `src-tauri/src/conf.rs` | Reads the `[server]` section of `client.conf`; writes changed values through `pkexec tee` (G24); lists the profiles (G3). Unit tests |
| `src-tauri/src/commands.rs` | The commands of §5. Each runs one CLI program, with arguments as a vector, never a shell. Checks setting keys against the lists of `04` §4 |
| `src-tauri/src/monitor.rs` | Polls `vpnctl status` every 2 s or when woken, works out `up` and `failed` once for the window and the tray, emits `status`; keeps one `vpnctl watch` child while the client runs and emits each line |
| `src-tauri/src/tray.rs` | Tray icon, tooltip and menu (Open, Connect/Disconnect, Quit; Quit disconnects the GUI's child first) |
| `src-tauri/src/main.rs` | Wires it up; closing the window hides it |
| `src/api.ts` | TS types, `invoke` and `listen` wrappers, small parsers |
| `src/strings.ts` | Every word the window shows (`04` §7) |
| `src/App.tsx` | Tabs, latest report, the fingerprint question |
| `src/StatusTab.tsx`, `SettingsTab.tsx`, `LogTab.tsx`, `ImportTab.tsx`, `FingerprintPrompt.tsx` | The screens |
| `src/icons.tsx` | The line icons of the mockup |
| `src/styles.css` | Tokens (`04` §6) and all styles |

## 3. The vpnctl output contract

What the GUI parses. Taken from `cli/vpnctl/control.cpp` and `cli/common/line_client.cpp` in the core at the time of writing. If the core changes any of it, this table and `vpnctl::parse` change in the same release. Once CC7 lands, the GUI runs vpnctl with `--format=json`, reads each answer with `serde_json`, and reads all settings with one `vpnctl get`; the format is in `05` "CC7 output format" (G26).

### Exit codes

| Code | Meaning | GUI handling |
|---|---|---|
| 0 | `OK` reply | Parse stdout |
| 1 | `ERR` reply. stderr is `vpnctl: <code> [text]` | `VpnctlError::Refused(text)` |
| 2 | Can't reach the socket, or bad usage. stderr is `vpnctl: can't connect to <path>: <strerror>` | `Permission denied` → `NoAccess` ([REQ-015]); `No such file or directory` or `Connection refused` → `NotRunning`; anything else → `Broken` ([REQ-014]) |

### Commands

| Call | stdout on success | Parsed into |
|---|---|---|
| `vpnctl status` | One `key=value` per line: `state`, `transport`, `tun_ip`, `tun_ip6`, `server`, `rx_packets`, `tx_packets`, `dropped`, `reconnects`, `rx_bytes`, `tx_bytes` (CC5), `since` | `Status` (without `since`). A missing key or a non-number counter is `Broken`. Unknown extra keys are ignored, so a later core may add `rx_bytes` (A-003) |
| `vpnctl get <key>` | `<key>=<value>` | The value. The key must equal the one asked |
| `vpnctl set <key> <value>` | nothing | `()` |
| `vpnctl disconnect` | nothing | `()` |
| `vpnctl fingerprint accept\|reject` | nothing | `()`. `ERR no_pending_fingerprint` → [REQ-020] |
| `vpnctl watch` | One event per line, without the `EVENT ` prefix, until the client closes the socket | Sent to the window as is (below) |
| `pkexec vpnctl import <path> [--force]` | `imported <name> into <dir>` | The line, shown to the user. Exit 126/127 → `cancelled` ([REQ-037]) |

### Events from `vpnctl watch`

Lines are `state <STATE>`, `fingerprint <ip> SHA256:<b64>`, `transport <tcp|udp> <reason>`, `setting <key> applied|rejected <reason>` and `reconnect <delay_ms> <reason>`. The frontend reads only the `fingerprint` line (`parseFingerprint` in `src/api.ts`); every line wakes the status poll.

## 4. What the window shows

There is no GUI state machine (G23). The circle shows the latest report:

| Report | Circle | Tray |
|---|---|---|
| `status.state = RUNNING` | Connected; under it transport, time, address | on |
| `status.state = RECONNECTING` | Reconnecting…; under it the next try and reason from the last `reconnect` line | busy |
| any other `status.state`, or no status while the GUI's child runs | Connecting… | busy |
| no status, child exited with code ≠ 0 (not a dismissed password dialog) | Failed; a box gives a title and advice for the client's message (`04` §5), the message itself, and a link to the Log tab | alert |
| no status, `no_access`, while the GUI's child runs | Connecting…, with the hint to join group `vpnusers` | busy |
| no status, another `vpn-client` process runs | Connecting…, naming its process; Disconnect stops it | busy |
| no status, `no_access` or `broken` | Failed, with the reason | alert |
| no status, `not_running` | Disconnected | off |

A `fingerprint <ip> SHA256:<b64>` line from `vpnctl watch` opens the fingerprint question and raises the window. It closes when answered, when vpnctl answers `no_pending_fingerprint`, or when the client leaves `CONNECTING`.

## 5. Tauri commands and events

Only these are exposed (capability file, [NFR-009]). Errors are `{ kind: "refused" | "not_running" | "no_access" | "broken", message? }`.

| Command | Arguments | Runs | Returns |
|---|---|---|---|
| `connect` | `server` or `null`, `debugLogging`, `config` | `pkexec tee /etc/vpnclient/client.conf` when the server fields changed, then `pkexec vpn-client -c <config> [-v]` (returns once spawned; `<config>` from Settings, default `/etc/vpnclient/client.conf`) | – |
| `read_server` | `config` | reads the chosen config file | `{ ip, tcp_port, udp_port }` |
| `list_profiles` | – | lists `/etc/vpnclient` (names only, no file is opened) | the `*.conf` paths, sorted (G3) |
| `disconnect` | – | `vpnctl disconnect`, or `pkexec kill -TERM <pid>` when vpnctl can't reach the client (socket not up, or no access) and a `vpn-client` process runs | – |
| `logs` | – | – | the child's output so far, oldest first |
| `answer_fingerprint` | `accept` | `vpnctl fingerprint accept\|reject` | – |
| `get_setting` | `key` | `vpnctl get <key>` | value |
| `set_setting` | `key, value` | `vpnctl set <key> <value>` | – |
| `pick_bundle` | – | native file dialog | path or `null` |
| `import_bundle` | `path, force` | `pkexec vpnctl import <path> [--force]` | vpnctl's message; `refused: cancelled` for pkexec 126/127 |

| Event | Payload | When |
|---|---|---|
| `status` | `{ status, error, child: { running, last_exit: { code, cancelled, reason }, other_pid }, up, failed }` | Every poll |
| `vpn_event` | the line | Every `vpnctl watch` line |
| `log_line` | the line | Every line the child prints |
