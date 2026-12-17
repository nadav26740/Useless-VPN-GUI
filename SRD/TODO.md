# TODO

Follow the stages in order. Tick a box when its unit is done, built and tested.

## Stage 0: decisions and design
- [x] 0a Scope, stack, socket access, lifecycle (`01-decisions.md` G1–G14), 2026-12-17
- [x] 0b Layout A chosen from mockups A/B/C, frontend React 19 + TS (G5, G15), 2026-12-17
- [x] 0e Cut down to a small GUI over the CLI (G23), 2026-12-17
- [ ] 0c Owner reviews the SRD and closes A-001 to A-007 in `02-requirements.md` §6
- [ ] 0d Owner approves CC1–CC4 in the core repo (`05-core-changes.md`)

## Stage 1: core changes (in `useless-vpn`)
- [ ] 1 CC1 `paths.control_socket_group`, socket `0660 root:<group>`, docs and threat model
- [ ] 2 CC2 polkit rule, CC3 `RestartPreventExitStatus=1`, CC4 `vpnctl import` creates `--dir`

## Stage 2: the app
- [x] 3 Tauri 2 + React 19 + Vite + TS project, capability file with only the commands of `03` §5, CSP, 2026-12-17
- [x] 4 `vpnctl.rs`: run, exit codes, `status` and `get` parsing, unit tests, 2026-12-17
- [x] 5 `commands.rs`: connect, disconnect, fingerprint, settings, bundle import, 2026-12-17
- [x] 6 `monitor.rs` and `tray.rs`: status poll, watch child, tray icon and menu, hide on close, 2026-12-17
- [x] 7 Frontend: Status, Settings, Import tabs, fingerprint question, light and dark theme, 2026-12-17
- [ ] 8 CI: build, test and clippy for `src-tauri` and the frontend

## Stage 3: packaging
- [ ] 9 `.deb` with polkit rule, unit drop-in, postinst

## Stage 4: verification
- [ ] 10 Manual run against the real core on GNOME (with AppIndicator) and KDE: every user story, happy and exception paths
- [ ] 11 Measure NFR-001–005 and write the numbers here
