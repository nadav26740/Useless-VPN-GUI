# 05 Changes needed in the core

The GUI needs these changes in `useless-vpn`. Each one changes a core decision or file, so the owner approves it there first, and the core's docs change in the same commit (core `CLAUDE.md`). Until a change lands, the GUI's workaround applies.

| # | Change | Core decisions and docs touched | Why | Workaround until then |
|---|---|---|---|---|
| CC1 (approved 2026-12-17; done, core PR #3 merged into `main`) | New setting `paths.control_socket_group` (default empty = today's `0600` root-only). When set, the client `chown`s the socket to `root:<group>` and uses mode `0660` | C7, threat model R11 and G-goals, `04` §1 and §4, `05-os-integration`, `control_server.hpp` `SOCKET_MODE`, `client.conf.example` | Lets `vpnusers` run vpnctl without sudo (G11). Use: `control_socket_group = vpnusers` under `[paths]` | `sudo chmod 666 /run/vpnclient/control.sock` after each Connect, for testing only. Without it the GUI can't read the status or show the fingerprint question |
| CC2 (approved 2026-12-18) | Ship a polkit rule `50-useless-vpn.rules`: members of `vpnusers` may run `/usr/local/bin/vpn-client -c /etc/vpnclient/client.conf`, with or without `-v`, through `pkexec` (action `org.freedesktop.policykit.exec`, checking `program` and `command_line`) without a password | `11`/install docs, `config/` | Connect from the GUI without a password (G12) | pkexec asks for the admin password at each Connect |
| CC3 | Not needed while the GUI runs the client itself (G12). Still useful for the systemd unit: add `RestartPreventExitStatus=1` | `config/vpn-client.service`, client guide §2 | Exit 1 is always fatal (C2); `Restart=on-failure` restarts it forever | – |
| CC4 (done, already in core `main`: `cli/vpnctl/import.cpp`) | `vpnctl import` creates `--dir` (0755) when it is missing | `04` §5 | One-step import from the GUI | – |
| CC6 (done, already in core `main`: `loop/src/uv.cpp` ignores it, and log writes ignore errors) | The client ignores `SIGPIPE` | `main.cpp`, `05-os-integration` | When the GUI quits or crashes, the client's next log line would kill it by `SIGPIPE` with routes, DNS and the kill switch still in place. (The socket folder is already created by the client: `LineServer::bind` makes it) | Quit disconnects first (G17) |
| CC5 (approved 2026-12-18) | `status` adds `rx_bytes`, `tx_bytes` and `since=<iso>` | `04` §4, `03` | Byte rates and real uptime (A-003) | Packets per second and uptime from events |
| CC7 (approved 2026-12-18) | New vpnctl option `--format=json`: every command prints its answer as JSON instead of text. The JSON shape of each answer is set in the core's docs when CC7 is designed | `04` §4, vpnctl docs, `cli/vpnctl` | A machine-readable output the GUI can rely on (A-002, G26) | The GUI parses the text output of `03` §3 |

## Security note for CC1

Today only root can steer the client (threat model R11). With CC1, any member of `vpnusers` can also disconnect, change settings and turn the kill switch off. That is the point of the GUI, but the threat model must say it:

- Membership of `vpnusers` is the new trust boundary. Add only people who may control this machine's VPN.
- The socket still refuses everyone else. The client already checks every `set` value (C11), so a member can't do more than vpnctl allows.
- `fingerprint accept` from a member trusts a new server. The fingerprint is shown in full before that ([REQ-018], [REQ-021]).
- The default stays root-only, so existing installs change nothing.
