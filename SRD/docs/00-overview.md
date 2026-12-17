# 00 Overview

## Goal

Give a Linux desktop user a window and a tray icon to run the useless-vpn client without a terminal. The GUI connects and disconnects, shows the tunnel state live, changes runtime settings, answers the unknown-server fingerprint question, and imports a user bundle.

The GUI adds no VPN logic. Everything it does goes through two things that already exist: the `vpnctl` command and the `vpn-client.service` systemd unit. The core project (`~/infinity/gits/useless-vpn`) stays the source of truth for how the client behaves.

## System at a glance

```
 ┌───────────────────── useless-vpn-gui (runs as the desktop user) ─────────────────────┐
 │  React 19 + TS webview  ◄── Tauri IPC (commands, events) ──►  Rust backend          │
 │  (window, screens)                                            ├─ VpnctlRunner ──────┼──► vpnctl status|get|set|disconnect|fingerprint
 │                                                                ├─ EventWatcher ─────┼──► vpnctl watch   (one long-lived child)
 │  Tray icon + menu  ◄──────────────────────────────────────────┤                     │
 │                                                                ├─ pkexec ───────────┼──► vpn-client (child of the GUI, output = Log tab)
 │                                                                └─ BundleImporter ───┼──► pkexec vpnctl import <bundle>
 └──────────────────────────────────────────────────────────────────────────────────────┘
                                                      vpnctl ──► /run/vpnclient/control.sock (0660, group vpnusers) ──► vpn-client (root)
```

## How it fits the core

| Core piece | What the GUI uses it for | Core doc |
|---|---|---|
| `vpnctl` (socket commands) | status, settings, disconnect, fingerprint answer, events | `SRD/docs/04-config-and-control.md` §4–5 |
| `vpnctl import` | installing a bundle from the server admin | `04` §5, `10` §5 |
| `vpn-client.service` | starting the client, and knowing whether it runs | `config/vpn-client.service` |
| Client exit codes | 0 = normal stop, 1 = fatal error | `03-client-architecture.md` §5 |

The GUI needs four small changes in the core (socket group, polkit rule, unit restart policy, import folder). They are listed in `05-core-changes.md` and need the owner's approval in the core repo.

## Document map

| File | Contents |
|---|---|
| `01-decisions.md` | Every decision taken with the owner, with the chosen option |
| `02-requirements.md` | Scope, user stories, functional and non-functional requirements, interfaces, constraints, open items |
| `03-architecture.md` | Processes, Rust modules, the vpnctl output contract, the GUI state machine, Tauri commands and events |
| `04-ui-design.md` | Layout A: window, screens, tray menu, states, design tokens, copy |
| `05-core-changes.md` | What the core project has to change for the GUI, for the owner to approve |
| `06-build-and-conventions.md` | Repo layout, toolchain, dependencies, code style, tests, packaging |
| `../TODO.md` | The plan, stage by stage |

Mockups for layout A (and the rejected B and C) are on the design canvas: https://claude.ai/artifact/6sjSAB5pBFk1gLXv8oPiRs

## Glossary

| Term | Meaning |
|---|---|
| Client | The `vpn-client` process, running as root under systemd |
| GUI | This project: the Tauri app `useless-vpn-gui`, running as the desktop user |
| Backend | The Rust half of the GUI |
| Frontend | The React half of the GUI, running in the WebKitGTK webview |
| Client state | One of `STARTUP`, `CONNECTING`, `NETWORK_SETUP`, `RUNNING`, `RECONNECTING`, `TERMINATING`, as `vpnctl status` reports it |
| GUI state | The state the GUI shows. It adds `OFF`, `STARTING`, `FINGERPRINT` and `FAILED` to the client states (`03` §4) |
| Bundle | The file from the server admin that holds the client key, the server's host key and `client.conf` |
| vpnusers | The Unix group whose members may control the client through the GUI |
