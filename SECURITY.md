# Security

## Reporting a vulnerability

Please report security problems privately, not in a public issue. Use GitHub's private report form: [Report a vulnerability](https://github.com/nadav26740/Useless-VPN-GUI/security/advisories/new).

Include:
- the GUI version (the release, or the commit you built) and the core version or commit,
- what an attacker can do, and what they need first (for example, a local account in `vpnusers`),
- the steps to reproduce it.

You should get an answer within 7 days. Once a fix is released, the advisory is published, with credit to you unless you ask otherwise.

A problem in the VPN client itself (`vpn-client`, `vpnctl`, the protocol or the crypto) belongs to the [core repo](https://github.com/nadav26740/Useless-VPN). Report it there, following its own security policy.

## Supported versions

Only the newest release, and `main`, get security fixes.

## What the GUI is trusted with

The GUI is a small window over the client's command-line programs. Reports about any of these are welcome:

- **It never runs as root.** It starts the client with `pkexec`. Members of the `vpnusers` group may start `/usr/local/bin/vpn-client -c /etc/vpnclient/client.conf` (with or without `-v`) without a password, through the core's polkit rule. Any other path or argument asks for the admin password.
- **It never reads key material.** It doesn't open `client_key` or a bundle file: `vpnctl import` reads the bundle, run through `pkexec`.
- **It never starts a program through a shell.** Every program runs with a fixed absolute path and separate arguments.
- **The window can call only the app's own commands.** Its only plugin is the file picker for bundles, used from the Rust side. There is no shell, file system or network plugin, and the window loads only bundled files (Content Security Policy `default-src 'self'`).
- **It writes no files** outside its own settings, except the server address the user typed, written to the chosen config file through `pkexec tee`.

## Known limits

- **Membership of `vpnusers` is the trust boundary.** Any member can start the client, disconnect it, change its settings, turn the kill switch off and accept a new server's key. Add only people who may control this machine's VPN.
- **A user who accepts a fingerprint without comparing it** can be connected to the wrong server. The GUI shows the full fingerprint before asking.
- **Anyone with root, or with the user's own account,** can change what the GUI shows or does.

The client's full threat model is in the core repo's [`SRD/docs/13-threat-model.md`](https://github.com/nadav26740/Useless-VPN/blob/main/SRD/docs/13-threat-model.md).
