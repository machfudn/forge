# Development Setup (`INSTALL.md`)

Panduan ini menjelaskan cara menyiapkan lingkungan development **Forge Desktop** (Pure Rust + `anomalyco/rune`) di **Windows**, **macOS**, dan **Linux**.

---

## 1. Prasyarat Umum

- **Rust Toolchain** (Edition 2024, `rustc` >= 1.85):
  Install melalui [rustup.rs](https://rustup.rs/).
- **Git**: Pastikan `git` tersedia di `PATH`.
- **Koneksi Internet** pada build pertama untuk mengunduh crate `anomalyco/rune` dan dependensinya.

---

## 2. Setup per Sistem Operasi

### Windows
1. Install **Visual Studio Build Tools 2022** (atau Visual Studio) dengan workload **Desktop development with C++** agar linker `link.exe` dan Windows SDK tersedia.
2. Verifikasi toolchain dari PowerShell:
   ```powershell
   rustc --version
   cargo --version
   ```

### macOS
1. Install Xcode Command Line Tools:
   ```bash
   xcode-select --install
   ```
2. Metal dan Cocoa frameworks sudah tersedia secara bawaan untuk backend GPU `rune`.

### Linux (Debian/Ubuntu)
Install dependensi sistem untuk windowing, GPU (`wgpu`/Vulkan), dan file dialog (`rfd`):
```bash
sudo apt update
sudo apt install -y build-essential pkg-config libx11-dev libxkbcommon-dev \
  libwayland-dev libgtk-3-dev libdbus-1-dev libvulkan1 mesa-vulkan-drivers
```

---

## 3. Menjalankan & Menguji

```bash
# 1. Jalankan seluruh unit test & Rune headless UI tests
cargo test --workspace

# 2. Jalankan aplikasi desktop Forge
cargo run -p forge-app

# 3. Jalankan Forge CLI / TUI
cargo run -p forge-cli -- --help

# 4. Build release binary
cargo build --release -p forge-app
```
