# 05 Changes needed in the core

The GUI needs these changes in `useless-vpn`. Each one changes a core decision or file, so the owner approves it there first, and the core's docs change in the same commit (core `CLAUDE.md`). Until a change lands, the GUI's workaround applies.

| # | Change | Core decisions and docs touched | Why | Workaround until then |
|---|---|---|---|---|
| CC1 (approved 2026-12-17; done, core PR #3 merged into `main`) | New setting `paths.control_socket_group` (default empty = today's `0600` root-only). When set, the client `chown`s the socket to `root:<group>` and uses mode `0660` | C7, threat model R11 and G-goals, `04` §1 and §4, `05-os-integration`, `control_server.hpp` `SOCKET_MODE`, `client.conf.example` | Lets `vpnusers` run vpnctl without sudo (G11). Use: `control_socket_group = vpnusers` under `[paths]` | `sudo chmod 666 /run/vpnclient/control.sock` after each Connect, for testing only. Without it the GUI can't read the status or show the fingerprint question |
| CC2 (approved 2026-12-18; done, core PR #8 merged) | Ship a polkit rule `50-useless-vpn.rules`: members of `vpnusers` may run `/usr/local/bin/vpn-client -c /etc/vpnclient/client.conf`, with or without `-v`, through `pkexec` (action `org.freedesktop.policykit.exec`, checking `program` and `command_line`) without a password | `11`/install docs, `config/` | Connect from the GUI without a password (G12) | pkexec asks for the admin password at each Connect |
| CC3 | Not needed while the GUI runs the client itself (G12). Still useful for the systemd unit: add `RestartPreventExitStatus=1` | `config/vpn-client.service`, client guide §2 | Exit 1 is always fatal (C2); `Restart=on-failure` restarts it forever | – |
| CC4 (done, already in core `main`: `cli/vpnctl/import.cpp`) | `vpnctl import` creates `--dir` (0755) when it is missing | `04` §5 | One-step import from the GUI | – |
| CC6 (done, already in core `main`: `loop/src/uv.cpp` ignores it, and log writes ignore errors) | The client ignores `SIGPIPE` | `main.cpp`, `05-os-integration` | When the GUI quits or crashes, the client's next log line would kill it by `SIGPIPE` with routes, DNS and the kill switch still in place. (The socket folder is already created by the client: `LineServer::bind` makes it) | Quit disconnects first (G17) |
| CC5 (approved 2026-12-18; done, core PR #8 merged) | `status` adds `rx_bytes`, `tx_bytes` and `since=<iso>` | `04` §4, `03` | Byte rates and real uptime (A-003) | Packets per second and uptime from events |
| CC7 (approved 2026-12-18; done, core PR #8 merged) | New vpnctl option `--format=json`: every command prints its answer as JSON instead of text, and `vpnctl get` without a key returns every setting. Format in the section below | `04` §4, vpnctl docs, `cli/vpnctl` | A machine-readable output the GUI can rely on (A-002, G26) | The GUI parses the text output of `03` §3 |

## CC7 output format

Agreed with the owner on 2026-12-18 (G26). Without `--format=json` vpnctl prints what it prints today.

- Every command prints exactly one JSON object on one line to stdout, errors included. `watch` prints one object per line (JSON Lines). Nothing goes to stderr except the usage text.
- Exit codes stay as today: 0 on success, 1 when the client or the command refuses, 2 when the socket can't be reached or the usage is wrong.
- Objects are flat: no nesting except the `get` without a key (one object of settings). Absent values are `null`, not `none`. Counters and `delay_ms` are numbers. Setting values are always strings, as the client sends them.
- No format version field. New fields may be added at any time and readers ignore the ones they don't know. A field is never renamed or removed without the owner's approval in both repos.

| Call | stdout |
|---|---|
| `status` | `{"state":"RUNNING","transport":"udp","tun_ip":"10.8.0.2/24","tun_ip6":null,"server":"1.2.3.4","rx_packets":1200,"tx_packets":980,"dropped":0,"reconnects":0}`. With CC5 also `"rx_bytes":<n>,"tx_bytes":<n>,"since":"<ISO 8601 UTC>"`. `transport` is `"tcp"`, `"udp"` or `null` |
| `get <key>` | `{"key":"tunnel.kill_switch","value":"true"}` |
| `get` (no key) | `{"settings":{"tunnel.kill_switch":"true","tunnel.mtu":"1400",...}}`: every key `get` can read. New, also in text mode, where it prints one `key=value` per line. The control socket allows at most 1024 bytes per line, so vpnctl may send one `get` per key over one connection |
| `set`, `disconnect`, `fingerprint accept\|reject` | `{"ok":true}` |
| `import <bundle> ...` | `{"name":"alice","dir":"/etc/vpnclient"}` |
| `keygen <out_path>` | `{"public_key":"<the text printed today>"}` |
| any error | `{"error":"<code>","text":"<free text or empty>"}`. Exit 1: `<code>` is the client's `ERR` code as is (`rejected`, `busy`, `not_connected`, `invalid`, `unknown_key`, `no_pending_fingerprint`, `bad_command`, ...), or `import_failed` and `keygen_failed` for the offline commands. Exit 2: `no_access` (EACCES, EPERM), `not_running` (ENOENT, ECONNREFUSED), `usage`, `io` (anything else) |

Events from `watch`:

| Text today | JSON |
|---|---|
| `state <STATE>` | `{"event":"state","state":"<STATE>"}` |
| `fingerprint <ip> SHA256:<b64>` | `{"event":"fingerprint","server":"<ip>","fingerprint":"SHA256:<b64>"}` |
| `transport <tcp\|udp> <reason>` | `{"event":"transport","transport":"<tcp\|udp>","reason":"<reason>"}` |
| `setting <key> applied` / `rejected <reason>` | `{"event":"setting","key":"<key>","result":"applied\|rejected","reason":"<reason or empty>"}` |
| `reconnect <delay_ms> <reason>` | `{"event":"reconnect","delay_ms":<n>,"reason":"<reason>"}` |

The core needs no JSON library: the output is flat, so a small writer with string escaping (`"`, `\`, control characters as `\u00XX`) is enough.

## Security note for CC1

Today only root can steer the client (threat model R11). With CC1, any member of `vpnusers` can also disconnect, change settings and turn the kill switch off. That is the point of the GUI, but the threat model must say it:

- Membership of `vpnusers` is the new trust boundary. Add only people who may control this machine's VPN.
- The socket still refuses everyone else. The client already checks every `set` value (C11), so a member can't do more than vpnctl allows.
- `fingerprint accept` from a member trusts a new server. The fingerprint is shown in full before that ([REQ-018], [REQ-021]).
- The default stays root-only, so existing installs change nothing.
