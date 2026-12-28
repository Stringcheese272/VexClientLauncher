# VexClient Launcher

A Windows launcher for [VexClient](https://vexclient.dev), licensed under the Apache License 2.0 (see `LICENSE`).

The launcher is written in Rust. The current app is the `native` crate: a native UI drawn with egui, sharing the backend modules in `src/`. The root crate (Tauri 2 with the HTML/CSS/JS UI in `ui/`) is the earlier version and is kept for reference.

Releases are signed: only builds signed with the release key are installed by the self-updater. The private key is never part of this repository.

## What it does
- **First run**: a sign-in screen with **Login with Microsoft Account** or **Use Offline Mode**. It can't be skipped until one is chosen.
- **Home** (Lunar-style): a big Launch button with a version picker, your instances, a VexClient modules preview, the account card and game output.
- **Instances** (Modrinth-style): one per version (VexClient 1.21.11 / 26.1 / 26.2 / 26.3 / 26.4 are created on first run), plus your own Fabric or vanilla instances on any release. Each instance has its own folder, mods, resource packs and shaders, plus memory, resolution, Java arguments and Fabric loader version.
- **Browse**: searches Modrinth for mods, resource packs and shaders, and the VexClient backend for CurseForge mods and modpacks. Install CurseForge mods into an instance or create an instance from a CurseForge modpack; downloads are resolved by the backend without exposing its API key.
- **Launching**: downloads Minecraft (Mojang piston-meta), Fabric (meta.fabricmc.net), the right Java (Adoptium Temurin JRE), assets and libraries, all checked by SHA-1. Then it installs or updates the VexClient jar and Fabric API, and starts the game.
- **VexClient jar**: comes from `vex_jar_dir` (your local `saternclientfork\jars` build folder, detected automatically on this PC) or else from `https://vexclient.dev/jars/<mc>/` at the website's `CLIENT_VERSION`.
- **Offline accounts** start the game with `-Dvexclient.offline=true`. With that flag the mod never contacts the Vex servers.
- **Discord Rich Presence** shows "Chilling In The Launcher" while the launcher is open.
- **Self-update**: signed updates from the website (see RELEASING.md).
- **No ads.**

## Build
```powershell
cargo build --release        # target\release\vexlauncher.exe
.\release.ps1 -Notes "..."   # signed release + latest.json in dist\
```
Data lives in `%USERPROFILE%\.vexlauncher` (config.json, accounts.json, instances, shared libraries/assets/runtimes).

Keep `CURSEFORGE_API_KEY` configured only on the VexClient backend server. The launcher sends searches through the backend proxy and never stores or transmits the key.

See **MICROSOFT_AUTH.md** for Microsoft sign-in setup and **RELEASING.md** for publishing updates.

## Files
- `src/main.rs`: Tauri commands, launch/stop, command-line launch
- `src/game.rs`: version JSON, Fabric profile, libraries, natives, assets, arguments
- `src/auth.rs`: offline and Microsoft (device code → XBL → XSTS → Minecraft) accounts
- `src/java.rs`: Adoptium JRE download
- `src/modrinth.rs`: search and install
- `src/curseforge.rs`: CurseForge search and install through the key-hiding backend proxy
- `src/vex.rs`: VexClient jar sync
- `src/updater.rs`, `src/bin/vexrelease.rs`: signed self-update
- `ui/`: the interface
- `release-key/private.key`: **secret**, gitignored. Back it up.
