<div align="center">
  <h1>Forge Desktop</h1>
  <strong>Klien Git desktop native, GPU-rendered, cepat, dan bebas telemetri yang dibangun dengan Pure Rust &amp; <code>anomalyco/rune</code></strong>

  [![Latest Release](https://img.shields.io/github/v/release/machfudn/forge-desktop?style=flat-square&color=2563eb)](https://github.com/machfudn/forge-desktop/releases/latest)
  [![Rust](https://img.shields.io/badge/Rust-2024%20edition-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
  [![Rune](https://img.shields.io/badge/UI-anomalyco%2Frune-7c3aed?style=flat-square)](https://github.com/anomalyco/rune)
  [![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-gray?style=flat-square)](https://github.com/machfudn/forge-desktop/releases/latest)
  [![License: GPL v3](https://img.shields.io/badge/license-GPLv3-blue?style=flat-square)](LICENSE)

  [English](README.md) • [Bahasa Indonesia](README.id.md) • [Panduan Instalasi Dev](INSTALL.md) • [Arsitektur](docs/architecture-and-maintenance-plan.md)

</div>

---

Forge Desktop adalah klien Git desktop terkompilasi dengan rendering GPU yang dirancang untuk startup instan, penggunaan memori rendah, dan privasi lokal penuh. Dibangun **100% menggunakan Rust** dan [`anomalyco/rune`](https://github.com/anomalyco/rune) (tanpa WebView maupun Node.js), aplikasi ini terhubung langsung ke GitHub, GitLab, Bitbucket, dan Azure DevOps sambil mengeksekusi perintah Git secara lokal.

> [!NOTE]
> Forge Desktop berjalan sepenuhnya di mesin lokal Anda tanpa telemetri atau pelacakan di latar belakang. Semua token autentikasi dan kredensial dienkripsi di dalam keyring bawaan sistem operasi Anda.

---

## Arsitektur (Workspace Rust 5-Crate)

- **`crates/forge-core`**: Logika bisnis murni (Git engine, AI assistant, diagnostics, integrasi sistem, PTY terminal, updater).
- **`crates/forge-theme`**: Design tokens & 4 skin visual (`Default`, `Blueprint`, `Neobrutalism`, `Riso`) dalam mode Dark & Light.
- **`crates/forge-i18n`**: Lokalisasi Bahasa Inggris (`en`) dan Bahasa Indonesia (`id`) + parser error Git.
- **`crates/forge-app`**: Aplikasi desktop Rune GPU-rendered (Changes, Diff, History + Commit Graph, Terminal Drawer, Command Palette, 21 Modal).
- **`crates/forge-cli`**: CLI & Interactive TUI (`ratatui`) lintas platform.

---

## Fitur Utama

- **Multi-Provider Git Hosting**: Mendukung GitHub, GitLab, Bitbucket, dan Azure DevOps (cloud & enterprise) dengan penyimpanan keyring native.
- **Staging Granular & Diff Viewer**: Stage/unstage file, inspeksi diff, serta undo commit dengan aman.
- **History Dinamis & Commit Graph**: Grafik lane berwarna, detail commit, serta wizard interactive rebase & bisect.
- **Terminal Drawer Terintegrasi**: Eksekusi shell lintas platform (`powershell.exe`, `zsh`, `bash`, `sh`) dengan streaming output langsung.
- **4 Skin Visual & UI Dwibahasa**: Beralih antara skin `Default`, `Blueprint`, `Neobrutalism`, dan `Riso`, serta bahasa `en`/`id`.

---

## Build dari Source

Lihat [INSTALL.md](INSTALL.md) untuk prasyarat lengkap per sistem operasi (Windows, macOS, Linux).

```powershell
# Jalankan seluruh test workspace (core, cli, theme, i18n, dan headless UI tests Rune)
cargo test --workspace

# Jalankan aplikasi desktop
cargo run -p forge-app

# Jalankan CLI / TUI
cargo run -p forge-cli -- --help
```
