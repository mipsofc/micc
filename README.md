# Micc

A native Windows voice changer and soundboard. [Download the Windows x64 installer](https://github.com/mipsofc/micc/releases/latest/download/Micc-Setup.exe).

Micc starts with transmission off. For virtual cable routing, select CABLE Input in Micc and CABLE Output as the microphone in your chat app.

![Micc home](Micc.png)

## Updates

Choose **About > Check for updates** to query the latest stable GitHub release. After confirmation Micc downloads the installer, verifies its SHA-256 digest against GitHub, opens setup and closes. Windows PowerShell and HTTPS access to GitHub are required. Installing over the previous version preserves your sound bank.

## Build and release

Use stable Rust on Windows x64 with the Windows SDK resource compiler (MSVC) or windres and ar on PATH (GNU). Run these commands from the repository root with Inno Setup 7 on PATH.

```powershell
cargo fmt --check
cargo test --release
cargo build --release
iscc Micc.iss
```

Keep the version in Cargo.toml and Micc.iss in sync. Publish a stable GitHub release tagged vMAJOR.MINOR.PATCH with dist/Micc-Setup.exe attached under that exact filename. The updater ignores source commits and prereleases.

To regenerate Micc.ico, run node tools/app-icon.cjs with @resvg/resvg-js available.
