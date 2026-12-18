# 04 UI design (layout A)

Mockups: https://claude.ai/artifact/6sjSAB5pBFk1gLXv8oPiRs (artboards A1 and A2). B and C were rejected.

## 1. Window

- Size 400 × 700, not resizable below that, may grow taller. Title `useless-vpn`. Native window frame.
- Four tabs at the bottom: **Status**, **Settings**, **Log**, **Import** (G15). The Log tab replaces Events and shows the client's own output. A failed run shows on the Status tab, in a red box under the button. The state text sits inside the circle.
- The fingerprint screen and the failure screen replace the Status tab content while they apply. They aren't separate windows.

## 2. Status tab

| Area | Content |
|---|---|
| Header | Server IP (`server` from status), else the profile's path. At the right, the Profiles button: a list of the `*.conf` files in `/etc/vpnclient` by name, without `.conf`, the one in use ticked. Picking one sets the config file (G3, G25). While a client runs, the list is shown but locked, with "In use; disconnect to change the profile" |
| Status ring | 120 px circle with a shield icon. Colour, icon and words per state (§5) |
| Status line | e.g. `over UDP · for 42 min · 10.8.0.2/24` |
| Main button | Connect, or Disconnect, full width, 48 px high |
| Traffic card | Title "Traffic", rx and tx bit rates (`4.2 Mb/s`, [REQ-011]), a 60 s sparkline of them, then IPv6, dropped, reconnects |
| Quick switches | Kill switch (`tunnel.kill_switch`), Fast path UDP (`tunnel.udp_enabled`) |

## 3. Tray

| GUI state | Icon | Tooltip |
|---|---|---|
| `OFF` | grey outlined shield | useless-vpn: disconnected |
| `STARTING`, `STARTUP`, `CONNECTING`, `NETWORK_SETUP`, `TERMINATING` | grey shield with dots | useless-vpn: connecting |
| `RUNNING` | green filled shield with tick | useless-vpn: connected (UDP) |
| `RECONNECTING` | amber shield with arrow | useless-vpn: reconnecting |
| `FINGERPRINT`, `FAILED` | red shield with `!` | useless-vpn: needs your attention |

Menu: `Open useless-vpn` · `Connect` or `Disconnect` · separator · `Quit`. Icons are monochrome symbolic SVGs plus colour versions, so they read on light and dark panels.

## 4. Settings tab

| Key | Control | Check before `set` | Editable |
|---|---|---|---|
| `tunnel.kill_switch` | switch | `true`/`false` | yes |
| `tunnel.udp_enabled` | switch | `true`/`false` | only in `RUNNING` |
| `tunnel.dns_servers` | text | 0–3 IPv4 addresses, comma separated; sent without spaces | yes |
| `tunnel.udp_silent_drop` | switch | `true`/`false` | yes |
| `tunnel.rekey_interval_s` | number | integer 60–3600 | yes |
| `logging.level` | select | `error`, `warn`, `info`, `debug` | yes |
| `logging.file` | text | – | read-only (restart-only in the core since PR #8) |
| `server.ip`, `server.tcp_port`, `server.udp_port` | text | – | read-only |
| `tunnel.tun_offload`, `tunnel.udp_offload` | switch | – | read-only |
| `paths.*` | text | – | read-only |

Each row shows its key in small type under the label, so the GUI and the docs use the same names. A switch changes at once; text and number fields apply on Enter or when focus leaves, with a spinner until vpnctl returns.

While the client isn't running, values come from `client.conf` (readable by everyone, `0644`) and every control is read-only with the note "Connect to change settings".

## 5. States, words and failures

| GUI state | Ring | Title | Line under it |
|---|---|---|---|
| `OFF` | grey | Disconnected | Your traffic goes out directly. |
| `STARTING`…`NETWORK_SETUP` | grey, spinning dots | Connecting… | Starting the client (`STARTING`, `STARTUP`, or no answer yet) / Logging in (`CONNECTING`) / Setting up the network (`NETWORK_SETUP`) / Stopping the client (`TERMINATING`) |
| `RUNNING` | green | Connected | over UDP · for 42 min · 10.8.0.2/24 |
| `RECONNECTING` | amber, dashed | Reconnecting… | Next try in 8 s · attempt 4 · reason. When the kill switch is on: "Nothing leaves this computer until the tunnel is back." |
| `FINGERPRINT` | blue | Check this server | Fingerprint card, "They match" and "Reject" |
| `FAILED` | red | Failed | The explanation below, plus Connect again |

Failure explanations ([REQ-023]), in the red box under the button: the title in bold, the text, then for a known message the client's own line in small mono type, and a link to the Log tab. The words are in `src/strings.ts` (`failures`, `otherFailure`).

| Client message | Title | Text |
|---|---|---|
| `HOST KEY CHANGED` | The server's key changed | The server's key is different from the saved one. This can mean an attack. Ask your admin; if the key really changed, import a new bundle. |
| `AUTH_FAILED` | Login refused | The server doesn't know your key. Ask your admin to add you, or import a new bundle. |
| `REVOKED` | Access removed | The admin removed your access. Ask your admin if this is a mistake. |
| fingerprint rejected | Server rejected | You rejected the server's fingerprint. Press Connect to see it again. |
| config file error (`client.conf`, `.conf line`) | Config file problem | Fix the config file (Settings › Config file), or import a bundle. |
| network setup failure | Couldn't set up the network | The client couldn't create tun0 or change routes. See the log. |
| privilege failure | Missing permissions | The client needs root. Press Connect again and enter the admin password. |
| anything else | Stopped with an error | The client's last error line, verbatim; without one, "The client exited with code N." or "The client was killed." |

## 6. Design tokens

| Token | Dark | Light | Use |
|---|---|---|---|
| `--bg` | `#0F141A` | `#F6F8FA` | window |
| `--surface` | `#141A21` | `#FFFFFF` | cards |
| `--border` | `#222B35` | `#D5DCE3` | lines |
| `--text` | `#E6EDF3` | `#141A21` | body |
| `--text-muted` | `#9AA7B4` | `#56636F` | labels (4.5:1 on `--surface` in both themes) |
| `--ok` | `#3DD68C` | `#1A7F4B` | connected |
| `--warn` | `#F5B54A` | `#9A5B00` | reconnecting |
| `--danger` | `#FF8A8A` | `#B42318` | failed |
| `--accent` | `#3B82F6` | `#1D5FD1` | primary button, links |

Type: Inter for UI, Space Grotesk for the state title, JetBrains Mono for addresses and fingerprints. Fonts are bundled ([NFR-010]). Radius 10–12 px, spacing on a 4 px grid.

## 7. Copy rules

Plain words, no jargon on the Status tab ("Fast path (UDP)", not `udp_enabled`). Config keys appear only as secondary text in Settings. All the window's strings live in `src/strings.ts`; the tray's are in `src-tauri/src/tray.rs`.
