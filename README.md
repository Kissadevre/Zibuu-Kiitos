# Kiitos

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/marca/kiitos-banner-en-oscuro.png">
  <img src="docs/marca/kiitos-banner-en-claro.png" alt="Kiitos: all your servers, in one place" width="800">
</picture>

[Español](README.es.md)

Kiitos is a cross-platform desktop app for server administration. It brings
the everyday tools of a system administrator into one place:

- **SSH terminal** with tabs, split panes, broadcast input, port forwarding,
  jump hosts and a local terminal.
- **SSH key vault**: generate, import and export Ed25519, RSA and ECDSA keys,
  deploy public keys, and use your system SSH agent.
- **SFTP transfers** between your computer and a host, or between two hosts.
- **Automations**: reusable steps and shell scripts run on one or many hosts,
  on demand or on a schedule.
- **Uptime checks**: ping, TCP, HTTP(S), DNS, TLS certificates, SSH commands,
  UDP/SNMP and databases, with alerts.
- **Zabbix integration** (7.0 LTS and later): problems, metrics and graphs
  from one or more Zabbix servers, with problem acknowledgement.
- **Server administration**: CPU, memory and disk overview, systemd services, live
  logs, Docker containers and remote file editing.
- **Remote desktops** over VNC, one at a time or as a mosaic, and an **RCON
  console** for Minecraft servers.
- **Encrypted backup** of the whole configuration, secrets included.

Monitoring and scheduled automations run while the app is open (it can stay in
the system tray). There is no background service and no cloud account.

## Status

Stable, in English and Spanish. Download it from
[Releases](https://github.com/Kissadevre/Zibuu-Kiitos/releases/latest). The
[user guide](docs/USUARIO.md) covers installation, including the macOS and Windows
warnings for unsigned apps, and every module. The design lives in
[`docs/`](docs/README.md). Both are in Spanish.

## Platforms

Windows 11, macOS 13 or later, and Ubuntu 24.04 or later (`.deb` and AppImage).

## Built with

[Tauri 2](https://tauri.app), Rust, Vue 3, TypeScript, PrimeVue and xterm.js.

## Security

Please report vulnerabilities privately as described in
[SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
