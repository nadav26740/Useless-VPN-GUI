# 01 Decisions

Decisions agreed with the project owner on 2026-12-17. Changing one needs the owner's approval, and the doc that depends on it has to be updated at the same time.

## Scope

| # | Topic | Decision |
|---|---|---|
| G1 | What the GUI covers | The client only. Server administration (`vpnserverctl`) stays on the command line |
| G2 | Platform | Linux desktops only (X11 and Wayland), the same distributions the core supports |
| G3 | One client, several profiles | The GUI controls the one client of the machine. Its profiles are the `*.conf` files in `/etc/vpnclient`: the button at the top right of the Status tab lists them, and picking one sets the config file (`-c`, G25) for the next Connect. Locked while a client runs. Only `client.conf` is covered by the CC2 polkit rule; another profile asks for the password (owner, 2026-12-18; replaces "no profile list") |

## Technology

| # | Topic | Decision |
|---|---|---|
| G4 | App framework | Tauri 2: a Rust backend and a web frontend in the system WebKitGTK webview |
| G5 | Frontend | React 19 with TypeScript, built with Vite. Chosen over Svelte and vanilla TS: inside Tauri the runtime cost difference is negligible (~60 KB gzipped vs ~3–10 KB, loaded from disk, next to a ~100 MB webview), so familiarity won |
| G6 | Frontend state | Plain `useState` in `App.tsx`, passed down by props. No reducer, context or state library (G23) |
| G7 | Styling | One plain CSS file with custom properties (the tokens in `04` §6). No CSS framework |
| G20 | Dependencies | As few as possible, and only popular, well-maintained ones. The owner decides on any less-known one before it is added (2026-12-17). npm, not pnpm |
| G21 | Crate layout | One crate, `src-tauri`, seven small files (G23). Replaces the two-crate workspace (owner, 2026-12-17) |
| G22 | Shared types | Hand-written TS types in `src/api.ts`, matching the Rust structs. `ts-rs` dropped (owner, 2026-12-17) |
| G23 | Size | The GUI is a small window over CLI programs: `vpnctl` and `pkexec`. No GUI-side state machine, no D-Bus library, no systemd, no notifications. About 1500 lines of Rust and TypeScript in all (owner, 2026-12-17) |
| G24 | Server fields | While not connected, the Status tab shows the server IP, TCP port and UDP port from `client.conf` under the Connect button. Changed values are checked (IPv4, ports 1–65535) and written with `pkexec tee /etc/vpnclient/client.conf` before the client starts, keeping every other line (owner, 2026-12-17) |
| G25 | Startup options | The Settings tab shows the client's startup arguments before connecting: `-v` (debug logging) as a switch and `-c` (config file, default `/etc/vpnclient/client.conf`) as a path field, both remembered between runs. The server fields read and write the chosen file. The path must be absolute, without spaces, and an existing file. Both are locked while a client runs or starts (they are in use); disconnect to change them. Only the default path can be covered by the CC2 polkit rule; another path asks for the password. The useless-vpn client has no others (`vpn-client [-c <config>] [-v]`); the `/usr/local/sbin/vpn-client` on this machine is a different program (owner, 2026-12-17) |

## How the GUI talks to the client

| # | Topic | Decision |
|---|---|---|
| G8 | Control channel | The backend runs the `vpnctl` binary. It never opens the control socket itself. The GUI depends only on vpnctl's documented arguments, output and exit codes (`03` §3) |
| G9 | Events | One long-lived `vpnctl watch` child while the client runs, restarted 2 s after it ends. Its lines wake the status poll and carry the fingerprint question |
| G10 | Status | `vpnctl status` is polled every 2 s, and at once after any event or command. The GUI also knows whether its own child runs and how its last run ended |
| G11 | Socket access | The control socket becomes `0660`, owned by group `vpnusers` (core change CC1). Members run vpnctl without sudo. The GUI never asks for a password for status, settings, disconnect or the fingerprint answer |
| G12 | Start and stop | Connect runs `pkexec /usr/local/bin/vpn-client -c /etc/vpnclient/client.conf` as a child of the GUI, no systemd (owner, 2026-12-17). The child's stdout and stderr are the Log tab; its last line before exit is the failure reason. Disconnect runs `vpnctl disconnect`; when the socket isn't up yet, `pkexec kill -TERM <pid>`. A polkit rule may let `vpnusers` run that one command without a password (CC2) |
| G13 | Bundle import | `pkexec vpnctl import <bundle> [--force]`. This is the only action that asks for an admin password |
| G14 | Privileges of the GUI | The GUI never runs as root and holds no key material. It never reads `client_key` |
| G26 | vpnctl output format | vpnctl gets an option `--format=json` that prints every answer as JSON (core change CC7). Once it lands, the GUI runs vpnctl with it instead of parsing text. Errors are JSON on stdout too, setting values are strings, `vpnctl get` without a key returns every setting, and there is no version field (`05` "CC7 output format"; owner, 2026-12-18, closes A-002) |

## Look and behaviour

| # | Topic | Decision |
|---|---|---|
| G15 | Layout | Layout A (mockup A1): a compact 400 × 700 window opened from a tray icon, tabs Status, Settings, Log and Import. The state text sits inside the circle. The fingerprint question covers the tabs while it is open |
| G16 | Tray | The tray icon shows the GUI state (off, connecting, connected, reconnecting, attention). Its menu has Open, Connect/Disconnect and Quit, since Tauri gets no tray click events on Linux |
| G17 | Closing the window | Closing the window hides it. The VPN keeps its state. Quit in the tray menu first disconnects a client the GUI started, because the client writes its log into the GUI and would die on a closed pipe (see CC6); a client started elsewhere is left alone |
| G18 | Theme | The dark theme of the mockups only, whatever the desktop uses (owner, 2026-12-17: the GUI must look like the mockup) |
| G19 | Settings that need a restart | `server.*`, `paths.*`, `logging.file` (owner, 2026-12-18), `tunnel.tun_offload` and `tunnel.udp_offload` are shown read-only, with a note that they need an edit of `client.conf` and a restart |

## Deferred

| Item | Status |
|---|---|
| Server admin GUI | Deferred (G1) |
| Making a key without a bundle (`vpnctl keygen`) in the GUI | Deferred. The bundle is the normal way (core S14) |
| Byte counters and uptime | Core change CC5 is in the core (2026-12-18). The traffic card shows bits per second from the byte counters; "connected for" still comes from events until the GUI reads `since` (A-003) |
| Events tab, desktop notifications, start at login, single instance | Dropped for size (G23). The Log tab shows the client's own output |
| Translations | Deferred. Strings are kept in one file so they can be added later |
