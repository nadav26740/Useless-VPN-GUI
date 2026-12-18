# TODO

Follow the stages in order. Tick a box when its unit is done, built and tested.

## Stage 0: decisions and design
- [x] 0a Scope, stack, socket access, lifecycle (`01-decisions.md` G1–G14), 2026-12-17
- [x] 0b Layout A chosen from mockups A/B/C, frontend React 19 + TS (G5, G15), 2026-12-17
- [x] 0e Cut down to a small GUI over the CLI (G23), 2026-12-17
- [x] 0f Client runs as a child of the GUI through pkexec, no systemd (G12); Log tab; dark theme only (G18), 2026-12-17
- [x] 0c Owner reviews the SRD and closes A-001 to A-007 in `02-requirements.md` §6, 2026-12-18
- [x] 0d Owner approves CC2, CC5 and CC7 (`05-core-changes.md`); CC1, CC4 and CC6 are already in core `main`, 2026-12-18

## Stage 1: core changes (in `useless-vpn`)
- [x] 1 CC1 `paths.control_socket_group`, socket `0660 root:<group>`, docs and threat model (core PR #3, merged)
- [x] 2 CC2 polkit rule for `pkexec vpn-client`, CC5 `status` bytes and `since`, CC7 `vpnctl --format=json` (core PR #8, merged), 2026-12-18

## Stage 2: the app
- [x] 3 Tauri 2 + React 19 + Vite + TS project, capability file with only the commands of `03` §5, CSP, 2026-12-17
- [x] 4 `vpnctl.rs`: run, exit codes, `status` and `get` parsing, unit tests, 2026-12-17
- [x] 5 `commands.rs`, `client.rs`: connect (child through pkexec), disconnect, logs, fingerprint, settings, bundle import, 2026-12-17
- [x] 6 `monitor.rs` and `tray.rs`: status poll, watch child, tray icon and menu, hide on close, 2026-12-17
- [x] 7 Frontend as mockup A1: Status (text in the circle, failure box, traffic, quick switches), Settings, Log, Import, fingerprint question, 2026-12-17
- [x] 7b Server IP and port fields under Connect, written with `pkexec tee` (G24), 2026-12-17
- [x] 7c Startup options in Settings: `-v` switch, `-c` path field (G25), 2026-12-17
- [x] 7d Traffic card in bits per second from CC5 `rx_bytes` and `tx_bytes` (REQ-011), 2026-12-18
- [x] 7e Profiles button at the top right of the Status tab: the `*.conf` files in `/etc/vpnclient` (G3); version 0.2.5, 2026-12-18
- [x] 8 CI: build, test and clippy for `src-tauri` and the frontend (`.github/workflows/ci.yml`, green on GitHub), 2026-12-18
- [ ] 8b Use CC5 `since` (real uptime) and CC7 (`--format=json` with `serde_json`, one `get` for all settings) once they land in the core
- [ ] 8c New logo
- [ ] 8d Name a profile when importing a bundle (today `vpnctl import` always writes `client.conf`)

## Stage 3: packaging
- [ ] 9 `.deb` with polkit rule, tmpfiles entry, postinst
- [ ] 9b AppImage (`npm run tauri build -- --bundles appimage`, SCP-008)

## Stage 4: verification
- [ ] 10 Manual run against the real core on GNOME (with AppIndicator) and KDE: every user story, happy and exception paths
- [ ] 11 Measure NFR-001–005 and write the numbers here
