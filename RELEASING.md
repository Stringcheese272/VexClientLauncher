# Releasing launcher updates

Installed launchers check `https://vexclient.dev/launcher/latest.json` when they start and every 30 minutes
(and from Settings → About & updates). When it names a newer version, they download it in the background,
check its SHA-256 and Ed25519 signature, and show **Update** in the top bar. It installs by itself when the
launcher isn't in use (no game running, nothing open, no input for 2 minutes) or on the next start; players
can turn that off in Settings → About & updates and press Update themselves.

Only builds signed with `release-key\private.key` are accepted. **Keep that file private and back it up.**
If it is lost, installed launchers can't take updates any more (players would have to download a new exe
by hand). Never commit or upload it. Its public half, `release-key\public.key`, is built into every exe.

## Steps

1. Bump `version` in `native\Cargo.toml` (e.g. `0.1.0` → `0.2.0`). That is the version the launcher reports.
2. In PowerShell, in this folder:

   ```powershell
   .\release.ps1 -NotesFile notes.md
   ```

   `notes.md` holds the patch notes players see before and after updating: one change per line, `- ` for
   bullets, `# ` for a heading. For a one-liner, `-Notes "What changed"` works too.

   This builds `dist\VexClientLauncher-<version>.exe` (plus a copy named `VexClientLauncher.exe` for the
   download button) and `dist\latest.json`.
3. Upload to the website, into `webroot/launcher/`:
   - `VexClientLauncher-<version>.exe` first,
   - then `latest.json` (upload it last, so no launcher sees it before the exe is there),
   - and `VexClientLauncher.exe` if the site links to it for new players.
4. Check `https://vexclient.dev/launcher/latest.json` in a browser. Cloudflare may cache it for a while;
   purge it there if the new version doesn't show up.

`UPDATE_URL` in `src/updater.rs` sets where launchers look. Change it before the first public release if
the files will live somewhere else.

## Command-line launch

`VexClientLauncher.exe --launch <instance-id> [--offline <name>]` starts an instance without the window
(handy for desktop shortcuts). Instance ids are the folder names under `%USERPROFILE%\.vexlauncher\instances`.
