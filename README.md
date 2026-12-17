# Useless-VPN-GUI

A desktop GUI for the useless-vpn Linux client: a tray icon and a small window to connect, watch the tunnel, change settings, confirm a new server and import a bundle.

It adds no VPN logic. It drives the client through `vpnctl` and the `vpn-client.service` systemd unit.

- Stack: Tauri 2 (Rust) and React 19 + TypeScript.
- Status: design done, code starting. See [`SRD/TODO.md`](SRD/TODO.md).
- Requirements and design: [`SRD/docs/`](SRD/docs/00-overview.md).

## Build

Needs Rust (stable), Node 22, and the Tauri system libraries:

```sh
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev build-essential
npm ci
npm run tauri dev
```

Tests: `npm test && cargo test --workspace`.

## License

Apache 2.0, see [LICENSE](LICENSE).
