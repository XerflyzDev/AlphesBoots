# AlphesBoots

Lightweight, reversible, anti-cheat-safe Windows gaming booster (**Rust `windows-rs` + Ephemeral Tauri v2**).

- **0 Game Handles · 0 Kernel Drivers**: Never opens, injects into, or modifies game processes or anti-cheat services (Vanguard, EAC, BattlEye, FACEIT AC).
- **Ephemeral UI (`0 MB RAM / 0 MB VRAM` in-game)**: Closing the dashboard window terminates `alphes-ui.exe` and its WebView2 child processes completely while `alphes-tray.exe` stays silently in the system tray (~1.8 MB private RAM) with global hotkey `Ctrl+Alt+B`.
- **Transactional & Reversible**: Every tweak records before/after state in an atomic write-ahead journal (`%LOCALAPPDATA%\AlphesBoots\state\journal.json`) with automatic startup crash recovery and one-click **Restore All (Panic Reset)**.

## Quick Start (Portable)

Keep `alphes-tray.exe` and `alphes-ui.exe` side-by-side in the same folder (`dist-portable/`):

1. Double-click **either** `alphes-ui.exe` or `alphes-tray.exe` — launching one automatically connects to or starts the other.
2. Press **`Ctrl+Alt+B`** (or use the dashboard / system tray menu) to toggle **Boost ON / OFF**.
3. Close the `AlphesBoots` window before launching your game: WebView2 exits completely (`0 MB VRAM`), while `alphes-tray.exe` remains in the system tray (~1.8 MB RAM) keeping Boost active until you toggle it off, exit the tray, or shut down Windows.

## Standard User vs. Run as Administrator

| Feature | Standard User | Run as Administrator |
| --- | --- | --- |
| Background EcoQoS + Idle Containment (with Foreground & WASAPI Audio Protection) | Works | Works |
| Hardware-Aware Power Boost (S0ix Overlay / S3 Cloned Plan, Dual-CCD AMD X3D Guard) | Works | Works |
| Wi-Fi Latency Mode (`WlanSetInterface` low-latency) | Works | Works |
| Safe Service Pause (`WSearch`, `BITS`, optional idle `Spooler` / `DiagTrack`; never edits `StartType`) | Gracefully skipped | Works |
| Read-Only Setup Advisor (Refresh Rate, Game Mode, HAGS, VBS/HVCI + FACEIT warning, Win11 Gaming DND) | Works | Works |

## Sharing With Friends

Zip the contents of `dist-portable/` (`alphes-tray.exe`, `alphes-ui.exe`, and `README.txt`) and extract all files into one folder.

- **Windows SmartScreen**: Because these portable binaries are unsigned, Windows Defender SmartScreen may display *"Windows protected your PC"* on first run. Click **More info → Run anyway**.
- **WebView2 Runtime**: Preinstalled on Windows 11 (and most updated Windows 10 systems). Only needed while the settings/dashboard window is open.

## Workspace Layout

- `crates/alphes-ipc` — Shared Named Pipe (`\\.\pipe\AlphesBoots.Control.v1`) newline-delimited JSON contract.
- `crates/alphes-core` — Orchestrator FSM, atomic journal + `REG_OPTION_VOLATILE` boot sentinel, denylist, 4 vetted Win32 tweaks, and read-only Setup Advisor.
- `crates/alphes-tray` — Pure Win32 system tray engine (`alphes-tray.exe`, zero GUI framework / zero WebView2), `RegisterHotKey`, WASAPI audio session guard, and hardened Named Pipe server.
- `apps/alphes-ui` — Ephemeral Tauri v2 + React + TypeScript + Tailwind dashboard (`alphes-ui.exe`).

## Building From Source

Prerequisites: Windows 10/11 (x64), Rust stable (`x86_64-pc-windows-msvc`), Visual Studio 2022 C++ Build Tools (with Windows 10/11 SDK), and Node.js.

```powershell
# If cargo is not yet in your current shell PATH:
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

# 1. Run workspace tests and build alphes-tray.exe
cargo.exe test --workspace
cargo.exe build --workspace --release

# 2. Build frontend assets (use npm.cmd if PowerShell ExecutionPolicy blocks .ps1)
Push-Location apps\alphes-ui
npm.cmd install
npm.cmd run build

# 3. Build standalone release alphes-ui.exe (embeds dist/ via default custom-protocol feature)
Push-Location src-tauri
cargo.exe test
cargo.exe build --release
Pop-Location
Pop-Location
```

Release binaries are written to:
- `target\release\alphes-tray.exe`
- `apps\alphes-ui\src-tauri\target\release\alphes-ui.exe`

Copy both `.exe` files into the same folder (for example, `dist-portable\`) to run or share portably.
