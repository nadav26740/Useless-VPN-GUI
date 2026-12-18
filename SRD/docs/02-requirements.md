# 02 Requirements: useless-vpn GUI

Version 0.1 | 2026-12-17 | Status: Draft | Owner: project owner

## Document conventions

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in RFC 2119.

Mandatory requirements use SHALL. IDs use the prefixes US (user story), REQ (functional), NFR (non-functional), INT (interface), CON (constraint), SCP (in scope), OOS (out of scope) and A (assumption or open item). Verification methods are Test, Inspection, Analysis and Demonstration. Numbers are never reused: a dropped item is marked Withdrawn.

**Simplified by G23 (2026-12-17).** The GUI was cut down to a small window over the CLI. These items are Withdrawn for now: REQ-002, REQ-009, REQ-017, REQ-024, REQ-030, REQ-033, REQ-038, REQ-040, REQ-042, REQ-043, INT-002 (systemd), INT-004 (journal) and INT-005 (notifications). INT-003 now covers `pkexec vpn-client` too. These are changed (G12, 2026-12-17): REQ-001 runs `pkexec vpn-client` as a child of the GUI; REQ-004 shows pkexec's or the client's message; REQ-007 runs `pkexec kill -TERM` on the child; REQ-022 uses the child's exit code; REQ-023 maps the child's last line; REQ-046 to REQ-049 apply to the Log tab, which lists the child's output. `03-architecture.md` describes what is built.

"The GUI" means the whole app. "The backend" and "the frontend" are its Rust and React halves (`00` glossary). "The user" is a desktop user in group `vpnusers`.

## 1. Overview

The useless-vpn client is controlled today with `sudo vpnctl` in a terminal. The GUI gives the same control to a desktop user: a tray icon that shows whether the tunnel is up, and a small window to connect, watch the state, change settings, confirm a new server and import a bundle. It reuses `vpnctl` and the systemd unit, and adds no VPN logic of its own.

## 2. Scope

### 2.1 Problem

Using the client needs a terminal, `sudo`, and knowledge of the config keys and the event format. A user can't see at a glance whether traffic is protected. Under systemd the unknown-server question is only visible through `vpnctl watch`, so a first connect without a bundle stalls with no visible prompt.

### 2.2 In scope

- [SCP-001] Start and stop the client from the GUI and the tray.
- [SCP-002] Show the client state, transport, tunnel addresses and counters live.
- [SCP-003] Read and change the runtime settings of `client.conf`.
- [SCP-004] Show the unknown-server fingerprint and send the user's answer.
- [SCP-005] Explain why the client stopped after a fatal error.
- [SCP-006] Import a user bundle.
- [SCP-007] Show the client's events since the GUI started.
- [SCP-008] Packaging as `.deb` and AppImage, with the polkit rule and the group setup.

### 2.3 Out of scope

- [OOS-001] Server administration (`vpnserverctl`): users, sessions, kick, bundles on the server.
- [OOS-002] Windows and macOS.
- [OOS-003] More than one client config or server on one machine.
- [OOS-004] Making a client key in the GUI (`vpnctl keygen`).
- [OOS-005] Editing settings that need a client restart (`server.*`, `paths.*`, `tunnel.tun_offload`, `tunnel.udp_offload`).
- [OOS-006] Any change to the wire protocol or to how the client behaves, beyond `05-core-changes.md`.

## 3. Functional requirements

### [US-001] Connect

As a user, I want to start the VPN with one click, so that my traffic is protected without opening a terminal.

**Happy Path**
1. The user selects Connect in the window or the tray menu.
2. The GUI starts `vpn-client.service` ([REQ-001]) and shows `Connecting` ([REQ-002]).
3. The client reaches `RUNNING`. The GUI shows `Connected`, the transport and the tunnel address ([REQ-010]).

**Exception Path E1: no config installed.** `/etc/vpnclient/client.conf` doesn't exist. The GUI SHALL not start the unit, and SHALL offer the Import screen. See [REQ-003].
**Exception Path E2: start refused.** systemd or polkit refuses the start (user not in `vpnusers`, unit missing). The GUI SHALL show the D-Bus error name and a fix hint. See [REQ-004].
**Exception Path E3: unit fails at once.** The unit goes to `failed` within 10 s. The GUI SHALL show the failure screen from [US-005].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-001] | The backend SHALL start the client by calling `StartUnit("vpn-client.service", "replace")` on `org.freedesktop.systemd1` over the system D-Bus. | [US-001] | Test |
| [REQ-002] | The GUI SHALL show the `STARTING` GUI state within 200 ms of the user's Connect action. | [US-001] | Test |
| [REQ-003] | The GUI SHALL disable Connect and link to the Import screen while `/etc/vpnclient/client.conf` doesn't exist. | [US-001] | Test |
| [REQ-004] | The GUI SHALL show the D-Bus error name and a one-line fix hint when `StartUnit` fails. | [US-001] | Test |
| [REQ-005] | The GUI SHALL disable Connect while the client state is anything but `OFF` or `FAILED`. | [US-001] | Test |

### [US-002] Disconnect

As a user, I want to stop the VPN, so that my traffic goes out directly again.

**Happy Path**
1. The user selects Disconnect.
2. The backend runs `vpnctl disconnect` ([REQ-006]). The client cleans up and exits with code 0, and the unit becomes inactive.
3. The GUI shows `Not connected` ([REQ-008]).

**Exception Path E1: socket unreachable.** vpnctl exits with code 2 while the unit is active. The backend SHALL stop the unit over D-Bus. See [REQ-007].
**Exception Path E2: stop takes too long.** The unit is still active 15 s after the request. The GUI SHALL say so and offer to stop it over D-Bus. See [REQ-009].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-006] | The backend SHALL disconnect by running `vpnctl disconnect`. | [US-002] | Test |
| [REQ-007] | The backend SHALL call `StopUnit("vpn-client.service", "replace")` when `vpnctl disconnect` exits with code 2 and the unit is active. | [US-002] | Test |
| [REQ-008] | The GUI SHALL show the `OFF` GUI state within 1 s of the unit becoming inactive. | [US-002] | Test |
| [REQ-009] | The GUI SHALL offer a forced stop when the unit is still active 15 s after a disconnect request. | [US-002] | Test |

### [US-003] See the tunnel live

As a user, I want to see at a glance whether the tunnel is up and how it is doing, so that I know my traffic is protected.

**Happy Path**
1. The user opens the window, or looks at the tray icon.
2. The GUI shows the state, transport, IPv4 and IPv6 tunnel addresses, server, received and sent bit rates, dropped packets and reconnects ([REQ-010]–[REQ-013]).

**Exception Path E1: vpnctl missing or broken.** vpnctl isn't found, or its output doesn't parse. The GUI SHALL show a blocking error naming the problem. See [REQ-014].
**Exception Path E2: permission denied.** vpnctl exits with code 2 and says permission denied while the unit is active. The GUI SHALL explain that the user must be in `vpnusers` and log in again. See [REQ-015].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-010] | The GUI SHALL show every field of `vpnctl status`: state, transport, tun_ip, tun_ip6, server, rx_packets, tx_packets, dropped, reconnects, rx_bytes and tx_bytes. | [US-003] | Test |
| [REQ-011] | The GUI SHALL show received and sent bits per second, computed from the `rx_bytes` and `tx_bytes` difference between two status polls, in the largest unit of Gb/s, Mb/s, Kb/s and b/s that fits (1 K = 1000; owner, 2026-12-18). | [US-003] | Test |
| [REQ-012] | The GUI SHALL show how long the client has been in `RUNNING`, counted from the `state RUNNING` event or, when the GUI started later, from the first poll that saw `RUNNING`. | [US-003] | Test |
| [REQ-013] | The tray icon SHALL show one of five images: off, connecting (`STARTING`, `STARTUP`, `CONNECTING`, `NETWORK_SETUP`), connected, reconnecting, attention (`FINGERPRINT`, `FAILED`). | [US-003] | Demonstration |
| [REQ-014] | The GUI SHALL show a blocking error naming the binary path or the unparsed line when vpnctl is missing or prints output that doesn't match `03` §3. | [US-003] | Test |
| [REQ-015] | The GUI SHALL show a `vpnusers` group hint when vpnctl reports permission denied on the socket. | [US-003] | Test |

### [US-004] Confirm an unknown server

As a user connecting to a server for the first time without a bundle, I want to see its fingerprint and accept or reject it, so that I don't trust a server I haven't checked.

**Happy Path**
1. The client emits `fingerprint <ip> SHA256:<b64>`. The GUI opens the window on the fingerprint screen and sends a desktop notification ([REQ-016], [REQ-017]).
2. The user compares the fingerprint with the admin's and selects "They match".
3. The backend runs `vpnctl fingerprint accept` ([REQ-018]). The client continues to `RUNNING`.

**Exception Path E1: user rejects.** The backend SHALL run `vpnctl fingerprint reject`. The client terminates with exit code 1, and the GUI shows `FAILED` with the reason "Server rejected" (`04` §5). See [REQ-019].
**Exception Path E2: question gone.** vpnctl answers `no_pending_fingerprint` (the client stopped or another tool answered). The GUI SHALL close the fingerprint screen and refresh the status. See [REQ-020].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-016] | The GUI SHALL show the fingerprint screen within 1 s of a `fingerprint` event, raising the window if it is hidden. | [US-004] | Test |
| [REQ-017] | The GUI SHALL send one desktop notification per `fingerprint` event. | [US-004] | Test |
| [REQ-018] | The GUI SHALL show the full fingerprint in a monospace font and SHALL run `vpnctl fingerprint accept` only after the user's explicit accept action. | [US-004] | Test |
| [REQ-019] | The backend SHALL run `vpnctl fingerprint reject` when the user rejects. | [US-004] | Test |
| [REQ-020] | The GUI SHALL close the fingerprint screen when vpnctl answers `no_pending_fingerprint`. | [US-004] | Test |
| [REQ-021] | The GUI SHALL NOT offer any default, timeout or "remember" action that accepts a fingerprint without the user's action. | [US-004] | Inspection |

### [US-005] Understand a fatal stop

As a user, I want to know why the VPN stopped by itself, so that I can fix it or ask the admin.

**Happy Path**
1. The client exits with code 1 (host key changed, AUTH_FAILED, network setup failure).
2. The GUI shows the `FAILED` state with the last error line of the client and a plain-language explanation ([REQ-022], [REQ-023]).

**Exception Path E1: no journal access.** The user can't read the system journal. The GUI SHALL show the exit code and unit result from D-Bus and a `journalctl -u vpn-client` hint. See [REQ-024].
**Exception Path E2: unknown error text.** The error line matches no known pattern. The GUI SHALL show the line as is. See [REQ-025].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-022] | The GUI SHALL enter the `FAILED` state when the unit stops with `ExecMainStatus` ≠ 0 or `Result` ≠ `success`. | [US-005] | Test |
| [REQ-023] | The GUI SHALL map the known fatal messages (`HOST KEY CHANGED`, `AUTH_FAILED`, `REVOKED`, fingerprint rejected, network setup failure, privilege failure) to the explanations in `04` §5. | [US-005] | Test |
| [REQ-024] | The GUI SHALL fall back to the D-Bus `ExecMainStatus` and `Result` values and a `journalctl` hint when it can't read the journal. | [US-005] | Test |
| [REQ-025] | The GUI SHALL show an unmatched error line verbatim. | [US-005] | Test |

### [US-006] Change settings

As a user, I want to change the kill switch, UDP, DNS, rekey and logging settings, so that I don't have to remember config keys.

**Happy Path**
1. The user opens Settings. The GUI reads each key with `vpnctl get` ([REQ-026]).
2. The user changes a value. The GUI checks it locally ([REQ-027]) and runs `vpnctl set <key> <value>` ([REQ-028]).
3. vpnctl exits with 0. The GUI shows the new value as saved.

**Exception Path E1: client refuses.** vpnctl exits with code 1 and prints `invalid`, `rejected`, `busy` or `not_connected`. The GUI SHALL put the control back to the old value and show the reason. See [REQ-029].
**Exception Path E2: client not running.** The client isn't running, so `get` and `set` are impossible. The GUI SHALL show the values read from `client.conf` as read-only. See [REQ-030].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-026] | The GUI SHALL read the editable keys of `04` §4 with `vpnctl get` each time the Settings screen opens. | [US-006] | Test |
| [REQ-027] | The backend SHALL accept only the keys of `04` §4 and SHALL check each value against that key's rule before running vpnctl. | [US-006] | Test |
| [REQ-028] | The backend SHALL apply a change with `vpnctl set <key> <value>`, passing key and value as separate arguments. | [US-006] | Test |
| [REQ-029] | The GUI SHALL restore the previous value and show vpnctl's error text when `vpnctl set` exits with code 1. | [US-006] | Test |
| [REQ-030] | The GUI SHALL show the settings from `client.conf` read-only while the client isn't running. | [US-006] | Test |
| [REQ-031] | The GUI SHALL keep the UDP switch disabled while the client state isn't `RUNNING`. | [US-006] | Test |
| [REQ-032] | The GUI SHALL show the keys of [OOS-005] read-only, with a note that they need a `client.conf` edit and a restart. | [US-006] | Inspection |

### [US-007] Import a bundle

As a new user, I want to import the bundle my admin sent me, so that I can connect without typing commands.

**Happy Path**
1. The user opens Import and picks the bundle file.
2. The GUI checks that the file starts with `-----BEGIN USELESS-VPN BUNDLE v1-----` and shows the bundle's `name` and server address ([REQ-033]).
3. The user confirms. The backend runs `pkexec vpnctl import <path>` ([REQ-034]). polkit asks for the admin password.
4. vpnctl prints `imported <name> into <dir>`. The GUI offers to delete the bundle file ([REQ-036]).

**Exception Path E1: already configured.** vpnctl refuses because `client_key` or `client.conf` exists. The GUI SHALL ask whether to replace them, and on yes SHALL run the import again with `--force`. See [REQ-035].
**Exception Path E2: password dialog cancelled.** pkexec exits with code 126 or 127. The GUI SHALL show "Import cancelled" and change nothing. See [REQ-037].
**Exception Path E3: client running.** The client is running. The GUI SHALL say the new config takes effect at the next connect, and SHALL offer to reconnect. See [REQ-038].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-033] | The GUI SHALL refuse a file that doesn't start with the bundle marker, or is larger than 64 KiB, before asking for a password. | [US-007] | Test |
| [REQ-034] | The backend SHALL import with `pkexec <vpnctl path> import <bundle path>`, with an absolute bundle path. | [US-007] | Test |
| [REQ-035] | The backend SHALL add `--force` only after the user confirms replacing the existing setup. | [US-007] | Test |
| [REQ-036] | The GUI SHALL offer to delete the bundle file after a successful import, and SHALL say that the file holds the private key. | [US-007] | Demonstration |
| [REQ-037] | The GUI SHALL treat pkexec exit codes 126 and 127 as a cancelled import. | [US-007] | Test |
| [REQ-038] | The GUI SHALL offer a reconnect when an import succeeds while the client runs. | [US-007] | Test |
| [REQ-039] | The GUI SHALL NOT read the bundle's `CLIENT_KEY` section into memory beyond the marker check. | [US-007] | Inspection |

### [US-008] Live in the tray

As a user, I want the GUI to sit in the tray, so that I can see the VPN state and act on it without keeping a window open.

**Happy Path**
1. The GUI starts at login ([REQ-040]) with its window hidden.
2. The tray icon shows the state ([REQ-013]). The menu offers Open, Connect or Disconnect, and Quit ([REQ-041]).

**Exception Path E1: no tray host.** The desktop has no StatusNotifierItem host (GNOME without the AppIndicator extension). The GUI SHALL open its window at start and SHALL quit when the window closes. See [REQ-042].
**Exception Path E2: second launch.** The user starts the GUI while it already runs. The running instance SHALL show its window and the new one SHALL exit. See [REQ-043].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-040] | The GUI SHOULD offer a "start at login" option, off by default, that installs an XDG autostart entry. A user who never enables it only loses the tray at login. | [US-008] | Test |
| [REQ-041] | The tray menu SHALL hold Open, one of Connect or Disconnect matching the state, and Quit. | [US-008] | Demonstration |
| [REQ-042] | The GUI SHALL keep its window open and quit on window close when no tray host is present. | [US-008] | Test |
| [REQ-043] | The GUI SHALL run as a single instance per user session. | [US-008] | Test |
| [REQ-044] | Closing the window SHALL hide it and SHALL NOT change the client state. | [US-008] | Test |
| [REQ-045] | Quit SHALL end the GUI and SHALL NOT change the client state. | [US-008] | Test |

### [US-009] Read the events

As a user, I want to see what the client did (state changes, transport switches, reconnects, setting results), so that I can understand a slow or dropped connection.

**Happy Path**
1. The user opens Events. The GUI lists the events since the GUI started, newest first, each with its local time ([REQ-046]).

**Exception Path E1: watch child dies.** `vpnctl watch` exits while the unit is active. The backend SHALL restart it with backoff and add a "missed events" marker. See [REQ-047].
**Exception Path E2: many events.** The list passes 1000 entries. The GUI SHALL drop the oldest. See [REQ-048].

| ID | Requirement | Traces to | Verification |
|---|---|---|---|
| [REQ-046] | The GUI SHALL list every line printed by `vpnctl watch`, with the local time it was received. | [US-009] | Test |
| [REQ-047] | The backend SHALL restart `vpnctl watch` after 0.5, 1, 2 and then every 5 s while the unit is active, and SHALL add a marker event at each restart. | [US-009] | Test |
| [REQ-048] | The GUI SHALL keep at most 1000 events in memory. | [US-009] | Test |
| [REQ-049] | The GUI SHALL let the user copy the event list as text. | [US-009] | Demonstration |

## 4. Non-functional requirements

### 4.1 Performance

| ID | Requirement | Verification |
|---|---|---|
| [NFR-001] | The GUI SHALL show its window within 1.5 s of launch on a machine with 4 cores and an SSD (cold webview start). | Test |
| [NFR-002] | The GUI SHALL show a client event in the window within 500 ms of vpnctl printing it. | Test |
| [NFR-003] | With the window hidden and the client `RUNNING`, the GUI SHALL use under 1% of one CPU core averaged over 60 s. | Test |
| [NFR-004] | The GUI SHALL use under 200 MB resident memory in total, webview processes included, after 24 h of running. | Test |
| [NFR-005] | The `.deb` package SHALL be under 15 MB. | Inspection |

### 4.2 Security

| ID | Requirement | Verification |
|---|---|---|
| [NFR-006] | The GUI SHALL run as the desktop user and SHALL NOT run with root privileges or file capabilities. | Inspection |
| [NFR-007] | The backend SHALL start every child process with an argument vector and SHALL NOT pass any string through a shell. | Inspection |
| [NFR-008] | The backend SHALL run vpnctl and pkexec by absolute path, set at build time and checked at start (owner root, not group- or world-writable). | Test |
| [NFR-009] | The frontend SHALL have access only to the Tauri commands of `03` §5. The shell, filesystem and HTTP plugins SHALL NOT be exposed to the webview. | Inspection |
| [NFR-010] | The webview SHALL load only bundled assets, with a CSP of `default-src 'self'`, no remote scripts, styles or fonts. | Inspection |
| [NFR-011] | The GUI SHALL NOT read, store or log `client_key` or the bundle's `CLIENT_KEY` section. | Inspection |
| [NFR-012] | The GUI SHALL write no file outside `~/.config/useless-vpn-gui/` and the XDG autostart entry, except deleting a bundle file the user asked it to delete. | Inspection |

### 4.3 Resilience

| ID | Requirement | Verification |
|---|---|---|
| [NFR-013] | A crash or kill of the GUI SHALL leave the client and the tunnel unchanged. | Test |
| [NFR-014] | The GUI SHALL detect a client started or stopped outside the GUI (`systemctl`, terminal) within 2 s. | Test |
| [NFR-015] | The GUI SHALL leave no `vpnctl` child running after it exits. | Test |

### 4.4 Usability and accessibility

| ID | Requirement | Verification |
|---|---|---|
| [NFR-016] | All text SHALL meet WCAG 2.1 AA contrast (4.5:1 body, 3:1 for text of 24 px and more) in both themes. | Analysis |
| [NFR-017] | Every action SHALL be reachable with the keyboard alone, with a visible focus ring. | Demonstration |
| [NFR-018] | State SHALL never be shown by colour alone: each state has its own text and icon shape. | Inspection |
| [NFR-019] | Click targets SHALL be at least 44 × 44 px. | Inspection |

## 5. External interfaces and constraints

### 5.1 External interfaces

| ID | System | Direction | Protocol and format | Requirement |
|---|---|---|---|---|
| [INT-001] | `vpnctl` | Outbound | Child process, argv in, UTF-8 lines out, exit code 0/1/2 | The backend SHALL parse only the outputs listed in `03` §3 |
| [INT-002] | systemd | Outbound | System D-Bus, `org.freedesktop.systemd1` Manager and Unit interfaces | The backend SHALL use `StartUnit`, `StopUnit`, and the `ActiveState`, `SubState`, `Result`, `ExecMainStatus` and `StateChangeTimestamp` properties, and SHALL follow `PropertiesChanged` signals |
| [INT-003] | polkit | Outbound | `pkexec` for import; polkit rule for unit start and stop | The GUI SHALL ask for a password only for import |
| [INT-004] | systemd journal | Inbound | `journalctl -u vpn-client -o json -n 50` | The backend SHALL read the last error line when it is allowed, and degrade as [REQ-024] when not |
| [INT-005] | Desktop notifications | Outbound | `org.freedesktop.Notifications` | The GUI SHALL notify on a fingerprint question, a fatal stop and a lost connection (`RECONNECTING` for more than 10 s) |
| [INT-006] | Tray host | Outbound | StatusNotifierItem through libayatana-appindicator | The GUI SHALL work without it ([REQ-042]) |

### 5.2 Constraints

- [CON-001] The GUI SHALL be built with Tauri 2, a Rust backend and a React 19 + TypeScript frontend (owner decision G4, G5).
- [CON-002] The GUI SHALL control the client only through `vpnctl`, systemd and pkexec. It SHALL NOT open the control socket or edit files under `/etc/vpnclient`.
- [CON-003] The GUI SHALL target Linux only.
- [CON-004] The GUI SHALL NOT need any change to the core beyond `05-core-changes.md`.
- [CON-005] Dependencies SHALL be limited to the allowlist in `06` §3. Adding one needs the owner's approval.

## 6. Assumptions and open items

| ID | Assumption or open question | Affects | Owner |
|---|---|---|---|
| [A-001] | The group is named `vpnusers`. Closed 2026-12-18: confirmed. | [REQ-015], CC1, CC2 | Owner |
| [A-002] | vpnctl's output (`03` §3) becomes a stable interface: the core keeps it, or bumps a version the GUI can check. Closed 2026-12-18: vpnctl gets `--format=json` (CC7, G26). | [INT-001] | Owner |
| [A-003] | `status` has no byte counters and no uptime. The GUI shows packets and derives uptime. Adding `rx_bytes`, `tx_bytes` and `since` to `status` is a possible later core change. Closed 2026-12-18: CC5 approved; the GUI shows packets until it lands. | [REQ-011], [REQ-012] | Owner |
| [A-004] | Thresholds proposed by the author, not given by the owner: 1.5 s start, 500 ms event latency, 1% CPU, 200 MB RAM, 15 MB package, 15 s stop timeout, 1000 events, 1 s / 5 s polling. Closed 2026-12-18: accepted, except the 15 s stop timeout ([REQ-009] is withdrawn) and the polling, which is 2 s (G10). | [NFR-001]–[NFR-005], [REQ-009], [REQ-048] | Owner |
| [A-005] | Users who aren't in `systemd-journal` or `adm` can't read the client's log lines. Should the package add `vpnusers` to a journal group, or should the client write `logging.file` readable by `vpnusers`? Closed 2026-12-18: no longer applies, the Log tab shows the child's own output (G12). | [REQ-024], [INT-004] | Owner |
| [A-006] | The unit restarts on failure today (`Restart=on-failure`), so a fatal exit 1 loops. CC3 proposes `RestartPreventExitStatus=1`. Closed 2026-12-18: no longer applies, the GUI runs the client itself (G12). | [US-005] | Owner |
| [A-007] | `vpnctl import` needs `/etc/vpnclient` to exist. CC4 proposes that import creates it. Until then the package creates it. Closed 2026-12-18: CC4 is in the core. | [US-007] | Owner |
