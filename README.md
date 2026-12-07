# AlphesBoots

Lightweight, reversible, anti-cheat-safe Windows gaming booster packaged as a **single portable executable (`AlphesBoots.exe`)** (**Rust `windows-rs` + Ephemeral Tauri v2**).

- **Single-File Multi-Mode Architecture**: One standalone `AlphesBoots.exe` handles both the pure Win32 system tray daemon (`--tray`) and the ephemeral dashboard UI (`--ui`) — zero companion `.exe` or `.dll` files required.
- **True Close-to-Tray (`0 MB RAM / 0 MB VRAM` in-game)**: Closing the dashboard window terminates the UI process and all WebView2 child processes completely (`0 MB VRAM`), while `AlphesBoots.exe --tray` remains silently in the system tray (**~2.2 MB private RAM**, **0 MB VRAM**) with global hotkey `Ctrl+Alt+B`.
- **0 Game Handles · 0 Kernel Drivers**: Never opens, injects into, or modifies game processes or anti-cheat services (Riot Vanguard, EAC, BattlEye, FACEIT AC).
- **Transactional & Reversible**: Every tweak records before/after state in an atomic write-ahead journal (`%LOCALAPPDATA%\AlphesBoots\state\journal.json`) with automatic startup crash recovery and one-click **Restore All (Panic Reset)**.

## Quick Start (Portable)

Download `AlphesBoots-v0.1.2-windows-x64-portable.zip` (or use `dist-portable/AlphesBoots.exe`):

1. Double-click **`AlphesBoots.exe`**. It automatically starts the lightweight background tray daemon (`AlphesBoots.exe --tray`) and opens the dashboard.
2. Press **`Ctrl+Alt+B`** (or click **Boost ON / OFF** in the dashboard or system tray menu).
3. Close the `AlphesBoots` window before launching your game: WebView2 exits completely (`0 MB VRAM`), while `AlphesBoots.exe --tray` stays in the system tray (~2.2 MB private RAM) keeping Boost active until you toggle it off, exit the tray, or shut down Windows.
4. Double-click `AlphesBoots.exe` again (or click the system tray icon) anytime to reopen the dashboard without spawning duplicate tray daemons.

### CLI Modes (`AlphesBoots.exe`)
- *(no args)* — Starts `--tray` if not already running, then opens (or focuses) the dashboard UI.
- `--tray` (or `--background`) — Runs strictly as the pure Win32 system tray engine + Named Pipe server (exits before any Tauri/WebView2 initialization).
- `--ui` — Opens (or focuses) only the dashboard UI window.

## Standard User vs. Run as Administrator

| Feature | Standard User | Run as Administrator |
| --- | --- | --- |
| Background EcoQoS + Idle Containment (protects foreground game, whitelist, and active WASAPI audio apps) | Works | Works |
| Hardware-Aware Power Boost (S0ix Overlay / S3 Cloned Plan, Dual-CCD AMD X3D Guard) | Works | Works |
| Wi-Fi Latency Mode (`WlanSetInterface` low-latency) | Works | Works |
| Safe Service Pause (`WSearch`, `BITS`, optional idle `Spooler` / `DiagTrack`; never edits `StartType`) | Gracefully skipped | Works |
| Read-Only Setup Advisor (Refresh Rate, Game Mode, HAGS, VBS/HVCI + FACEIT warning, Win11 Gaming DND) | Works | Works |

## Sharing With Friends

Share `AlphesBoots-v0.1.2-windows-x64-portable.zip` (or just `AlphesBoots.exe` + `README.txt`):

- **Windows SmartScreen**: Because this portable build is unsigned, Windows Defender SmartScreen may display *"Windows protected your PC"* on first run. Click **More info → Run anyway**.
- **WebView2 Runtime**: Preinstalled on Windows 11 (and most updated Windows 10 systems). Used only while the dashboard window is open and completely torn down when closed.

## Workspace Layout

- `crates/alphes-ipc` — Shared Named Pipe (`\\.\pipe\AlphesBoots.Control.v1`) newline-delimited JSON contract.
- `crates/alphes-core` — Orchestrator FSM, atomic journal + `REG_OPTION_VOLATILE` boot sentinel, immutable denylist (including `alphesboots.exe`), 4 vetted Win32 tweaks, and read-only Setup Advisor.
- `crates/alphes-tray` — Pure Win32 system tray library (`alphes_tray`) + optional standalone binary: `RegisterHotKey`, WASAPI audio session guard, **Concept 05 — Prism Grid Core** (`Λ` Idle / `Δ` Active) tray icons, and hardened Named Pipe server.
- `apps/alphes-ui` — Unified single-file `AlphesBoots.exe` combining `alphes_tray` (`--tray` mode) with the ephemeral Tauri v2 + React + TypeScript + Tailwind v4 dashboard (`--ui` / default mode).

## Building From Source

Prerequisites: Windows 10/11 (x64), Rust stable (`x86_64-pc-windows-msvc`), Visual Studio 2022 C++ Build Tools (with Windows 10/11 SDK), and Node.js.

```powershell
# If cargo is not yet in your current shell PATH:
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

# 1. Run workspace unit tests (alphes-ipc, alphes-core, alphes-tray)
cargo.exe test --workspace

# 2. Build frontend assets (use npm.cmd if PowerShell ExecutionPolicy blocks .ps1)
Push-Location apps\alphes-ui
npm.cmd install
npm.cmd run build

# 3. Run Tauri backend tests and build single-file release AlphesBoots.exe
Push-Location src-tauri
cargo.exe test
cargo.exe build --release
Pop-Location
Pop-Location
```

The standalone single-file release binary is written to:
- `apps\alphes-ui\src-tauri\target\release\AlphesBoots.exe`
