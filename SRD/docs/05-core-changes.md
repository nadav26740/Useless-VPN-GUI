# 05 Changes needed in the core

The GUI needs these changes in `useless-vpn`. Each one changes a core decision or file, so the owner approves it there first, and the core's docs change in the same commit (core `CLAUDE.md`). Until a change lands, the GUI's workaround applies.

| # | Change | Core decisions and docs touched | Why | Workaround until then |
|---|---|---|---|---|
| CC1 (approved by the owner 2026-12-17, to be built in the core repo) | New setting `paths.control_socket_group` (default empty = today's `0600` root-only). When set, the client `chown`s the socket to `root:<group>` and uses mode `0660` | C7, threat model R11 and G-goals, `04` §1 and §4, `05-os-integration`, `control_server.hpp` `SOCKET_MODE`, `client.conf.example` | Lets `vpnusers` run vpnctl without sudo (G11) | `sudo chmod 666 /run/vpnclient/control.sock` after each Connect, for testing only. Without it the GUI can't read the status or show the fingerprint question |
| CC2 | Ship a polkit rule `50-useless-vpn.rules`: members of `vpnusers` may run `/usr/local/bin/vpn-client -c /etc/vpnclient/client.conf` through `pkexec` (action `org.freedesktop.policykit.exec`, checking `program` and `command_line`) without a password | `11`/install docs, `config/` | Connect from the GUI without a password (G12) | pkexec asks for the admin password at each Connect |
| CC3 | Not needed while the GUI runs the client itself (G12). Still useful for the systemd unit: add `RestartPreventExitStatus=1` | `config/vpn-client.service`, client guide §2 | Exit 1 is always fatal (C2); `Restart=on-failure` restarts it forever | – |
| CC4 | `vpnctl import` creates `--dir` (0755) when it is missing | `04` §5 | One-step import from the GUI | The package creates `/etc/vpnclient` |
| CC6 | The client creates the folder of `paths.control_socket` (`/run/vpnclient`, 0755) when it is missing, and ignores `SIGPIPE` | `control_server.cpp`, `main.cpp`, `05-os-integration` | Without systemd nobody creates `/run/vpnclient`. When the GUI quits or crashes, the client's next log line would kill it by `SIGPIPE` with routes, DNS and the kill switch still in place | The package installs `/usr/lib/tmpfiles.d/useless-vpn.conf` (`d /run/vpnclient 0755 root root`); until then run `sudo mkdir -p /run/vpnclient` once per boot. Quit disconnects first (G17) |
| CC5 (optional) | `status` adds `rx_bytes`, `tx_bytes` and `since=<iso>` | `04` §4, `03` | Byte rates and real uptime (A-003) | Packets per second and uptime from events |

## Security note for CC1

Today only root can steer the client (threat model R11). With CC1, any member of `vpnusers` can also disconnect, change settings and turn the kill switch off. That is the point of the GUI, but the threat model must say it:

- Membership of `vpnusers` is the new trust boundary. Add only people who may control this machine's VPN.
- The socket still refuses everyone else. The client already checks every `set` value (C11), so a member can't do more than vpnctl allows.
- `fingerprint accept` from a member trusts a new server. The fingerprint is shown in full before that ([REQ-018], [REQ-021]).
- The default stays root-only, so existing installs change nothing.
