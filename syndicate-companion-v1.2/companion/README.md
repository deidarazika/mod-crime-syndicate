# Syndicate Companion v1.2 — Zero-Flag PC Bridge

Standalone Rust HTTP + WebSocket bridge for **Crime Syndicate** (`deidarazika/mod-crime-syndicate`).

---

## Build

```powershell
cd companion
cargo build --release
```

Output binary: `target\release\SyndicateCompanion.exe`

Both `[workspace]` in `Cargo.toml` and `.cargo/config.toml` clear inherited `/NOENTRY /NODEFAULTLIB` flags from the parent mod repo.

---

## Run (Zero Flags Required)

Double-click **`SyndicateCompanion.exe`** or launch it from any working directory (even `C:\WINDOWS\system32>`):

- All `web/*` assets are embedded right inside the binary via `include_str!` (`--web-dir` still works for live dev overrides).
- Auto-detects whichever VIper mod directory has the newest `state.json`:
  - `C:\Games\Grand Theft Auto VI\game\mods\viper-crime-syndicate`
  - `%LOCALAPPDATA%\VIper\mods\viper-crime-syndicate`
  - `%LOCALAPPDATA%\VODKA\mods\viper-crime-syndicate`
  - `%LOCALAPPDATA%\VIper\mods\crime-syndicate`
  (and re-checks periodically while offline).
- Auto-detects `phone_ui_hd.html` (if generated) or `phone_ui.html` relative to the exe, cwd, or `C:\Users\davic\mod-crime-syndicate\src\phone_ui.html`.
- Automatically opens `http://127.0.0.1:18768/pair` in your browser **only on first run** (`paired_devices == 0`).

### Optional CLI Flags

| Flag | Env Var | Default | Description |
| --- | --- | --- | --- |
| `--mod-dir <PATH>` | `SYNDICATE_MOD_DIR` | auto-detect | Override VIper mod data directory |
| `--phone-ui <PATH>` | `SYNDICATE_PHONE_UI` | auto-detect | Override `phone_ui.html` / `phone_ui_hd.html` path |
| `--web-dir <PATH>` | `SYNDICATE_WEB_DIR` | embedded | Override embedded web assets from disk |
| `--port <PORT>` | `SYNDICATE_PORT` | `18768` | HTTP + WebSocket listen port |
| `--poll-ms <MS>` | `SYNDICATE_POLL_MS` | `200` | `state.json` poll interval in ms |
| `--stale-ms <MS>` | `SYNDICATE_STALE_MS` | `5000` | Mark game offline after N ms without updates |
| `--lan-ip <IP>` | `SYNDICATE_LAN_IP` | auto-detect | Override detected private LAN IPv4 |
| `--mock` | `SYNDICATE_MOCK` | `false` | Emit mock `state.json` and auto-ack `cmd.json` |
| `--no-open` | `SYNDICATE_NO_OPEN` | `false` | Disable auto-opening `/pair` on first run |

---

## Windows Firewall (Private Networks Only)

```powershell
New-NetFirewallRule -DisplayName "Syndicate Companion" `
  -Direction Inbound -Protocol TCP -LocalPort 18768 `
  -Action Allow -Profile Private
```
