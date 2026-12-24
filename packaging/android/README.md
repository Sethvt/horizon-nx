# Always and Forever on Android (arm64)

## Build (GitHub does it)
1. Put this folder in a GitHub repository (GitHub Desktop: File > Add local repository, then Publish).
2. Every push runs `.github/workflows/android.yml`. In the Actions tab, open the run;
   when it is green, download `always-and-forever-apk` under Artifacts.
3. Unzip it on the phone and install `always-and-forever.apk` (allow installing unknown apps).

## Game files
Mojang's files are never in the APK. On the PC, after the game has run once:

    powershell -ExecutionPolicy Bypass -File packaging\android\export-game-files.ps1

Copy `Always and Forever game files.zip` from the Desktop to the phone, then in the app tap
Versions > Import game files and pick it.

## How it fits together
- `LauncherActivity.java`: the start screen, drawn as the PC launcher's love edition
  (`launcher/src/love_chrome.rs`): the couple scene, the sidebar (Play, Versions, Mods, Servers,
  Skins, Settings) with the account card and its menu, "Ready to play?" with the picker and PLAY.
  Landscape or portrait (in portrait the sidebar becomes a bar on top). Import, Play, crash dialog.
- `Accounts.java`: every Ely.by account on the phone (2FA aware): add, switch, refresh, remove.
  Kept in SharedPreferences; Play writes the active one to `files/session.json`.
- `ModsPage.java` + `Catalog.java` + `GameFiles.java`: Mods, Shader packs and Resource packs.
  Installed (on/off, delete) and Browse, from Horizon's registry
  (horizon-rust.github.io/horizon-mods/index.json) and Modrinth (api.modrinth.com/v2), filtered
  as the PC launcher filters them. Files go where the game reads them in `files/game`:
  `horizon-mods/<id>.hmod` (+ `horizon-mods.txt`), `shaderpacks/` (+ `horizon-graphics.txt`
  `pickedShaderPack`), `resourcepacks/` (+ `options.txt` `resourcePacks`). Java mods from
  Modrinth and native registry mods need the PC launcher (it ports / builds them).
- `VersionsPage.java`: the imported game version, Import / Replace game files, the worlds.
- `ServersPage.java` + `Nbt.java`: the game's `servers.dat`; Play joins with `--server`.
- `SettingsPage.java`: accounts, render distance (`--render-distance`), extra game arguments,
  keep screen on, and the `last-run.log` viewer with Copy.
- `Ui.java`, `Images.java`, `Net.java`: colours and widgets, icons and Ely.by faces, HTTP.
- `GameActivity.java`: a NativeActivity in its own process that loads `libhorizon_android.so`.
- `crates/horizon-android`: `android_main`; reads `launch-args.txt`, runs the game on a
  big-stack thread, writes `last-run.log` and `crash.txt` (shown by the start screen).
- `crates/horizon-client/src/android_host.rs`: the event loop on the activity.
- Signing key: `love-key.p12` (alias love, password alwaysandforever), so updates install over.
