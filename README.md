<!-- Improved compatibility of back to top link: See: https://github.com/othneildrew/Best-README-Template/pull/73 -->
<a id="readme-top"></a>



<!-- PROJECT TITLE AND SHIELDS -->
<div align="center">

# Useless VPN GUI
<!--
[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![License][license-shield]][license-url]
-->
  <p align="center">
    A small desktop window and tray icon for the <a href="https://github.com/nadav26740/Useless-VPN">Useless VPN</a> Linux client.
    <br />
    <a href="SRD/docs/00-overview.md"><strong>Explore the design »</strong></a>
    <br />
    <br />
    <a href="https://github.com/nadav26740/Useless-VPN">Useless VPN (core)</a>
    &middot;
    <a href="https://github.com/nadav26740/Useless-VPN-GUI/issues/new?labels=bug">Report Bug</a>
    &middot;
    <a href="https://github.com/nadav26740/Useless-VPN-GUI/issues/new?labels=enhancement">Request Feature</a>
  </p>
</div>



<!-- TABLE OF CONTENTS -->
<details>
  <summary>Table of Contents</summary>
  <ol>
    <li>
      <a href="#about-the-project">About The Project</a>
      <ul>
        <li><a href="#screenshots">Screenshots</a></li>
        <li><a href="#built-with">Built With</a></li>
      </ul>
    </li>
    <li>
      <a href="#getting-started">Getting Started</a>
      <ul>
        <li><a href="#prerequisites">Prerequisites</a></li>
        <li><a href="#installation">Installation</a></li>
      </ul>
    </li>
    <li><a href="#usage">Usage</a></li>
    <li><a href="#roadmap">Roadmap</a></li>
    <li><a href="#contributing">Contributing</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#contact">Contact</a></li>
    <li><a href="#acknowledgments">Acknowledgments</a></li>
  </ol>
</details>



<!-- ABOUT THE PROJECT -->
## About The Project

Useless VPN GUI connects and disconnects the Useless VPN client, shows whether the tunnel is up, and lets you change its settings without a terminal. It has no VPN logic of its own. It starts `vpn-client` through `pkexec` and talks to it only through the `vpnctl` command-line tool.

* **One button.** Connect starts the client and asks for the admin password. The circle shows Connecting…, Connected, Reconnecting…, Failed or Not connected.
* **Startup errors in plain words.** The window keeps the client's output in the Log tab, and when the start fails it shows the reason with a hint.
* **Server check.** The first time you connect to a server, the window shows its key fingerprint, and you accept it only if it matches the one your admin sent.
* **Settings.** You can change the kill switch, UDP fast path, DNS, rekey interval and log level while connected. Before connecting you can set the startup options (`-v` and `-c`) and the server's IP and ports.
* **Bundle import.** Pick the `.bundle` file your admin sent, and the client is set up.
* **Tray icon.** It shows the state, and its menu has Connect, Disconnect and Quit. Closing the window keeps the VPN as it is.
* **Small and careful.** One Rust crate with four dependencies (Tauri, its dialog plugin, Tokio, serde). The GUI never runs as root, never uses a shell to start a process and never reads key files.

| Part | Status |
|---|---|
| Status, Connect / Disconnect, failure reasons | Implemented |
| Fingerprint question | Implemented (needs a client with `control_socket_group`, see [Usage](#usage)) |
| Settings, startup options, server fields | Implemented |
| Log tab, bundle import, tray icon | Implemented |
| `.deb` package with a polkit rule | Planned |

> **Status:** the GUI is new and has been tried against the real client on one machine. If something fails, turn on **Debug logging (-v)** in Settings and keep the Log tab's text.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



### Screenshots

<div align="center">

| Not connected | Connected | New server | Settings |
|---|---|---|---|
| <img src="docs/screenshots/off.png" alt="Not connected, with the server fields under Connect" width="200" /> | <img src="docs/screenshots/connected.png" alt="Connected over UDP, with traffic and quick switches" width="200" /> | <img src="docs/screenshots/fingerprint.png" alt="The fingerprint question for a new server" width="200" /> | <img src="docs/screenshots/settings.png" alt="Settings while connected; the startup options are locked" width="200" /> |

</div>

_The screenshots use demo data: the address is from the documentation range 203.0.113.0/24._

<p align="right">(<a href="#readme-top">back to top</a>)</p>



### Built With

<div align="center">

[![Tauri][Tauri-shield]][Tauri-url]
[![Rust][Rust-shield]][Rust-url]
[![React][React-shield]][React-url]
[![TypeScript][TypeScript-shield]][TypeScript-url]
[![Linux][Linux-shield]][Linux-url]

</div>

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- GETTING STARTED -->
## Getting Started

The GUI runs on Linux only, and you build it from source for now.

### Prerequisites

* The [Useless VPN](https://github.com/nadav26740/Useless-VPN) client installed: `vpn-client` and `vpnctl` in `/usr/local/bin`. For the fingerprint question and settings without sudo, it needs the `paths.control_socket_group` setting, and to connect without a password, the core's polkit rule (both in the core's `main` branch).
* polkit's `pkexec` (`/usr/bin/pkexec`), which every desktop install has
* Rust (stable) and Node 22
* The Tauri system libraries

Debian / Ubuntu:
```sh
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev build-essential
```

On GNOME, the tray icon also needs the AppIndicator extension (Ubuntu has it on by default).

### Installation

1. Clone the repo
   ```sh
   git clone https://github.com/nadav26740/Useless-VPN-GUI.git
   cd Useless-VPN-GUI
   ```
2. Install the JavaScript packages
   ```sh
   npm ci
   ```
3. Build the `.deb` and the AppImage
   ```sh
   npm run tauri build
   ```
   They are written to `src-tauri/target/release/bundle/`.
4. Install the `.deb`
   ```sh
   sudo apt install ./src-tauri/target/release/bundle/deb/useless-vpn_0.2.5_amd64.deb
   ```

To run it from the source tree instead, use `npm run tauri dev`.

#### AppImage

Every release on the [Releases page](https://github.com/nadav26740/Useless-VPN-GUI/releases) has a ready-built AppImage. To build it yourself, for distributions without `apt`:
```sh
npm run tauri build -- --bundles appimage
```
The build downloads Tauri's AppImage tools on the first run, so it needs internet access. The file is written to `src-tauri/target/release/bundle/appimage/`. Make it executable and run it:
```sh
chmod +x src-tauri/target/release/bundle/appimage/useless-vpn_0.2.5_amd64.AppImage
./src-tauri/target/release/bundle/appimage/useless-vpn_0.2.5_amd64.AppImage
```
Running an AppImage needs FUSE 2: on Ubuntu 24.04 `sudo apt install libfuse2t64`, on older releases `libfuse2`. The AppImage holds only the GUI. The client, the `vpnusers` group and the polkit rule come from the core install, as above.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- USAGE EXAMPLES -->
## Usage

**Once, let your user talk to the client.** The client's control socket is root-only by default. Create a group, join it, and tell the client to open the socket to that group:

```sh
sudo groupadd --system vpnusers
sudo usermod -aG vpnusers $USER            # then log out and back in
sudoedit /etc/vpnclient/client.conf        # under [paths], add one line:
                                           #   control_socket_group = vpnusers
```

Members of `vpnusers` can disconnect the VPN, change its settings and accept a new server's key, so add only people who may control this machine's VPN.

**If you have no client config yet**, open the **Import** tab and choose the `.bundle` file your admin sent you. It asks for the admin password once.

**Several servers?** Put one config file per server in `/etc/vpnclient`, such as `home.conf` and `work.conf`. The button at the top right of the **Status** tab lists them; pick one before you connect. Only `client.conf` connects without a password through the polkit rule.

**Connect.** On the **Status** tab, check the server IP and ports under the Connect button, then press **Connect** and enter the admin password. If you changed the fields, the window first saves them to the config file, which asks for the password once more.

The first time you connect to a server, the window asks you to compare its fingerprint. Press **They match** only if every character matches the one your admin sent.

**While connected**, the Status tab shows the transport, uptime, tunnel address and traffic in Gb/s, Mb/s, Kb/s or b/s. The **Settings** tab changes the client's live settings, and the **Log** tab shows its output.

**Disconnect** with the button or the tray menu. **Quit** in the tray menu disconnects first, then closes the GUI.

| Tab | |
|---|---|
| Status | the state, Connect / Disconnect, server fields, traffic, kill switch and UDP switches |
| Settings | startup options (`-v`, `-c`; locked while connected) and the live settings |
| Log | the client's output since the GUI started, with a Copy button |
| Import | install a `.bundle` file with `vpnctl import` |

_For more, see the design documents:_

| Document | |
|---|---|
| [Decisions](SRD/docs/01-decisions.md) | what was agreed and why |
| [Requirements](SRD/docs/02-requirements.md) | what the GUI must do |
| [Architecture](SRD/docs/03-architecture.md) | processes, commands, the `vpnctl` output contract |
| [UI design](SRD/docs/04-ui-design.md) | screens, words and colors |
| [Core changes](SRD/docs/05-core-changes.md) | what the GUI needs from the client |

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- ROADMAP -->
## Roadmap

- [x] Design: decisions, requirements, mockups
- [x] Core change CC1: open the control socket to one group
- [x] The app
    - [x] `vpnctl` runner and output parsing
    - [x] Client as a child process through `pkexec`, with the Log tab and failure reasons
    - [x] Status, Settings, Log and Import tabs, fingerprint question, tray icon
    - [x] Startup options and server fields
- [ ] CI: build, test and clippy on every push
- [x] Core changes CC2, CC5 and CC7
    - [x] polkit rule, so Connect needs no password for `vpnusers`
    - [x] `vpnctl status` reports bytes and the connect time
    - [x] `vpnctl --format=json`
- [ ] `.deb` package with the polkit rule
- [ ] Manual test on GNOME and KDE, and measured start-up time and memory

The detailed plan is in [`SRD/TODO.md`](SRD/TODO.md). See the [open issues](https://github.com/nadav26740/Useless-VPN-GUI/issues) for proposed features and known issues.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- CONTRIBUTING -->
## Contributing

Contributions are welcome. If you have a suggestion that would make this better, please fork the repo and create a pull request. You can also simply open an issue with the tag "enhancement".

The full guide is in [CONTRIBUTING.md](CONTRIBUTING.md). Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md). Report security problems privately, as [SECURITY.md](SECURITY.md) explains, and see [SUPPORT.md](SUPPORT.md) for where to ask for help.

1. Fork the Project
2. Create your Feature Branch (`git checkout -b feature/AmazingFeature`)
3. Build and test (see below)
4. Commit your Changes (`git commit -m 'Add some AmazingFeature'`)
5. Push to the Branch (`git push origin feature/AmazingFeature`)
6. Open a Pull Request

Before you open a pull request, check that the formatting, the tests, the build and clippy pass:

```sh
npm test
npm run build
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

The GUI is meant to stay small: please open an issue before adding a dependency or a new module. The rules are in [`SRD/docs/06-build-and-conventions.md`](SRD/docs/06-build-and-conventions.md). Changes to the client itself belong in the [core repo](https://github.com/nadav26740/Useless-VPN).

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- LICENSE -->
## License

Distributed under the Apache License 2.0. See [`LICENSE`](LICENSE) for more information.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- CONTACT -->
## Contact

Nadav Mordechai - [@nadav26740](https://github.com/nadav26740)

Project Link: [https://github.com/nadav26740/Useless-VPN-GUI](https://github.com/nadav26740/Useless-VPN-GUI)

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- ACKNOWLEDGMENTS -->
## Acknowledgments

* [Tauri](https://tauri.app/), [React](https://react.dev/) and [Vite](https://vite.dev/)
* [polkit](https://github.com/polkit-org/polkit), whose `pkexec` starts the client
* [Best-README-Template](https://github.com/othneildrew/Best-README-Template)

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- MARKDOWN LINKS & IMAGES -->
<!-- https://www.markdownguide.org/basic-syntax/#reference-style-links -->
[contributors-shield]: https://img.shields.io/github/contributors/nadav26740/Useless-VPN-GUI.svg?style=for-the-badge
[contributors-url]: https://github.com/nadav26740/Useless-VPN-GUI/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/nadav26740/Useless-VPN-GUI.svg?style=for-the-badge
[forks-url]: https://github.com/nadav26740/Useless-VPN-GUI/network/members
[stars-shield]: https://img.shields.io/github/stars/nadav26740/Useless-VPN-GUI.svg?style=for-the-badge
[stars-url]: https://github.com/nadav26740/Useless-VPN-GUI/stargazers
[issues-shield]: https://img.shields.io/github/issues/nadav26740/Useless-VPN-GUI.svg?style=for-the-badge
[issues-url]: https://github.com/nadav26740/Useless-VPN-GUI/issues
[license-shield]: https://img.shields.io/github/license/nadav26740/Useless-VPN-GUI.svg?style=for-the-badge
[license-url]: https://github.com/nadav26740/Useless-VPN-GUI/blob/main/LICENSE
<!-- Shields.io badges -->
[Tauri-shield]: https://img.shields.io/badge/Tauri_2-24C8D8?style=for-the-badge&logo=tauri&logoColor=white
[Tauri-url]: https://tauri.app/
[Rust-shield]: https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white
[Rust-url]: https://www.rust-lang.org/
[React-shield]: https://img.shields.io/badge/React_19-20232A?style=for-the-badge&logo=react&logoColor=61DAFB
[React-url]: https://react.dev/
[TypeScript-shield]: https://img.shields.io/badge/TypeScript-3178C6?style=for-the-badge&logo=typescript&logoColor=white
[TypeScript-url]: https://www.typescriptlang.org/
[Linux-shield]: https://img.shields.io/badge/Linux-FCC624?style=for-the-badge&logo=linux&logoColor=black
[Linux-url]: https://kernel.org/
