# Breeze for phones (Android)

The Breeze app for Minecraft on phones (Bedrock Edition, "Pocket Edition").
The plan and where it stands: [docs/MOBILE_PLAN.md](../docs/MOBILE_PLAN.md).

Tauri 2 (Rust and a React 19 front end), Android first. It shares no code
with the launcher: the launcher's Rust is about Java and Windows folders. The
add-on checks in `src-tauri/src/addon.rs` follow the launcher's
`bedrock_install_addon` rules and the colours follow its `BreezeV2.css`.

## What it does

- **Breeze account.** Sign-in is the API's device-code flow
  (`POST /auth/device/start`, `/auth/device/poll`, the website's flow): the
  app shows a code and opens Microsoft's page in the browser; the API checks
  the Microsoft account, owns every Microsoft token and mints the Breeze
  session. The phone keeps only that Breeze session, in the app's private
  storage (`session.json` in the app data folder), and the page never sees it:
  every request is made by Rust (`src-tauri/src/lib.rs`).
- **Home.** The team's announcements (`GET /announcements`, as the launcher
  shows) and the changelog (`GET /changelog`, as breezeclient.net shows).
- **The add-on.** `GET /bedrock/addon`, then the file; its size must be what
  the API announced and its SHA-256 must match, or nothing is handed over.
  The file is saved in the app's own cache (`<cache>/addon/`) and handed to
  Minecraft (`com.mojang.minecraftpe`) as a read-only content URI through an
  `ACTION_VIEW` intent; the game imports it itself. The app never writes into
  the game's folders. Kotlin: `handoff/android/`.
- **Packs.** Add a pack with Android's file picker, or open a pack file with
  Breeze (or share it to Breeze) from the browser or a file manager:
  `.mcpack`, `.mcaddon`, `.mcworld`, `.mctemplate`. Kotlin copies it into the
  app's `cache/incoming/` (512 MB at most); `src-tauri/src/packs.rs` checks
  it (a zip, a pack manifest or a world, size caps, no path leaving the zip,
  the kind matching the extension) and the app shows each pack's name, type
  and version. "Send to Minecraft" hands it over from `cache/packs/` the same
  way as the add-on. The Packs tab links to MCPEDL; Modrinth has Java
  Edition content only.
- **Bedrock accounts.** The sign-in asks the API for a Breeze account from the
  Xbox profile when the Microsoft account has no Java Edition
  (`allowBedrock`); Account then says Java cosmetics do not apply.
- **Play.** Opens Minecraft, or says plainly that it is not installed.

Only `api.breezeclient.net` (https) gets requests. A test build may name a
stand-in at compile time (`BREEZE_API_BASE`, loopback or the emulator's
`10.0.2.2` only); a player's build is made without it.

## Layout

| Path | What |
| --- | --- |
| `src/` | The screens (sign-in, Home, Add-on, Packs, Account) |
| `src-tauri/` | The app crate: commands, add-on and pack checks, trusted hosts |
| `handoff/` | A small Tauri plugin: the Kotlin hand-off to Minecraft (FileProvider, intents, `<queries>`), the file picker and Open with Breeze (`OpenPackActivity`) |
| `scripts/public-build/` | `push.sh` and `mobile.yml`: build and test on the public build repository |
| `scripts/emulator-test.sh` | The emulator test CI runs |
| `scripts/standin-api.cjs` | A local stand-in API for the emulator test: the API's real add-on and sign-in routes, with Microsoft and Xbox answered by it |

`src-tauri/gen/` (the Android project) is not kept: CI makes it with
`tauri android init` on every build, and everything Breeze adds to Android
lives in `handoff/android/`.

## Build

Builds and tests run on the public `utaib/Breeze-Client-compile`
([docs/BUILD.md](../docs/BUILD.md)), never on this repository's Actions:

```bash
"breeze mobile/scripts/public-build/push.sh" <build repository clone>
"breeze mobile/scripts/public-build/push.sh" --apk <clone> <run id> mobile-0.2.0_test_N
"breeze mobile/scripts/public-build/push.sh" --empty <clone> <run id>
```

The run builds a universal APK (arm64, armv7, x86_64) with the runner's
Android SDK and NDK, signs it with a debug key made in the run and thrown
away, builds a second APK pointed at the stand-in API, and runs both in an
Android 14 emulator (see `scripts/emulator-test.sh`). It also records what
Modrinth's API offers (`modrinth.txt` with the results).

Locally (needs Node 22, Rust, JDK 17, the Android SDK and NDK):

```bash
npm ci
npx tauri android init
npx tauri android build --apk
```

`cd src-tauri && cargo test` runs the unit tests on a desktop (Linux needs
`libwebkit2gtk-4.1-dev`); `cargo test live_addon -- --ignored` checks the
live add-on download and hash.

## The release key (the owner's, not made by a session)

Test builds are signed with a throwaway debug key, so each test APK has a
different signature: uninstall the previous test build before installing a
new one. A build for breezeclient.net needs one permanent release key. If it
is lost, installed apps can never be updated again, so:

1. On your own computer (with a JDK), make the key:

   ```bash
   keytool -genkeypair -v -keystore breeze-release.jks -alias breeze \
     -keyalg RSA -keysize 4096 -validity 10000
   ```

   Choose a strong password. Never put the file or the password in a
   repository, a chat or the API's env.
2. Keep two backups of `breeze-release.jks` and its password (for example a
   password manager and an offline USB stick).
3. Signing a release: build the unsigned APK
   (`npx tauri android build --apk`), then

   ```bash
   zipalign -p 4 app-universal-release-unsigned.apk aligned.apk
   apksigner sign --ks breeze-release.jks --ks-key-alias breeze --out Breeze.apk aligned.apk
   apksigner verify --print-certs Breeze.apk
   ```

   on your computer. If CI should sign later, the key would go in the build
   repository's encrypted Actions secrets, which is the owner's call (that
   repository is public).
4. For Google Play later: Play App Signing keeps Google's key and this one
   becomes the upload key.
