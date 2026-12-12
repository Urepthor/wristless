# Wristless: notes for AI coding assistants

A tiny desktop clock widget in Rust. Windows is the main platform; macOS and Linux are labelled
experimental. Public repo, MIT. Website: `docs/` on GitHub Pages (https://urepthor.github.io/wristless/).

## Layout

- `src/host.rs`: the clock process (winit event loop, one transparent window per clock, ticks once a
  second, redraws only when the face's SVG changed). Fullscreen hiding, shortcut "peek", burn-in shift.
- `src/platform/`: the only per-OS code (`windows.rs` layered windows; `gl.rs` for macOS/Linux). Keep
  platform differences tiny; shared behaviour belongs in shared code.
- `src/settings_ui.rs`: the Settings window (egui), a separate process started with `--settings`.
- `src/setup.rs`: Windows self-installer. One exe is installer, app and uninstaller: named `*setup*`
  or passed `/VERYSILENT` = install; `--uninstall [--quiet]` = remove. Older updaters pass Inno flags.
- `src/update.rs`: daily GitHub release check and one-click update. `src/menu.rs`: right-click and tray
  menus as data. `src/config.rs`: `settings.toml` (user-editable) and `state.toml` (positions).
- `src/face.rs`, `template.rs`, `expr.rs`, `render.rs`: watch faces (`face.toml` + `face.svg`), a safe
  template/expression language, rendering with resvg. Built-in faces: `assets/faces/`.
- `src/timer.rs`: timers/stopwatches (state in `state.toml`, `{timer…}` placeholders, the hook command,
  `timers.json`, `--timer` requests). Faces using `{timer…}` draw it; others get `assets/timer-badge/`.
  `src/sound.rs`: alarm sounds via the OS (MCI / afplay / pw-play…); built-ins made by
  `assets/sounds/make.py`. No timer, no work: keep it that way.

## Rules

- Never show popups for updates or news: they go in the right-click and tray menus only.
- Clocks must never take focus or disturb fullscreen games.
- Commit as `Urepthor <49963213+Urepthor@users.noreply.github.com>` (set in the repo's git config).
  Never commit a personal email address.
- Ask before force-pushing, re-tagging, or posting anything public under the owner's name
  (package catalogues such as winget, Reddit, AlternativeTo, new repositories).

## Build and test

```
cargo build --release
cargo test
cargo clippy --all-targets
cargo fmt --check
```

Testing the real app:
- Run a build with `WRISTLESS_CONFIG_DIR` pointing at a scratch folder, so it uses its own settings and
  its own single-instance lock (the installed copy keeps running).
- Careful: autostart is global. Any build that starts applies `start_with_system` to the real
  `HKCU\...\Run\Wristless` value, pointing it at that build or removing it. Afterwards check the Run
  value still points at `%LOCALAPPDATA%\Programs\Wristless\Wristless.exe`.
- To check a clock is visible, check it was drawn (window larger than 1x1, or a screenshot), not only
  that the window is shown.
- PowerShell's `Start-Process -Wait` on the installer hangs: it also waits for the clock it starts.

## Releasing

Semantic versioning with Keep a Changelog. While at 0.x: new features bump the minor version, fixes
the patch version.

1. Move `## [Unreleased]` notes into `## [X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md` and add its compare
   link at the bottom. Set `version` in `Cargo.toml`. Build and test.
2. Commit "Release X.Y.Z: ...", tag `vX.Y.Z`, push `main` and the tag.
3. `.github/workflows/release.yml` checks that tag, Cargo version and changelog agree, builds every
   platform and publishes the GitHub release with notes from the changelog. Windows is built for x64
   and ARM64 (`-arm64` downloads, on the `windows-11-arm` runner); each is installed, must draw a
   clock and uninstall cleanly (`.github/scripts/windows-smoke-test.ps1`) before anything is published.
   To try workflow changes without releasing, run it on a branch (`gh workflow run release.yml --ref`). If the macOS job fails on
   a runner or network problem, `gh run rerun <id> --failed`.

Windows downloads are not code-signed yet. The workflow signs through SignPath automatically once the
repo variable `SIGNPATH_ORGANIZATION_ID` and secret `SIGNPATH_API_TOKEN` exist (SignPath Foundation
turned the project down for now for lack of public visibility; reapply later).

## Website

- Plain HTML in `docs/`: home page, guide pages (one folder each), `sitemap.xml`, `robots.txt`,
  `llms.txt` (summary for AI assistants: keep it in step with features). New pages: add them to the
  sitemap, the home page's guides grid and every page's footer.
- After changing pages, notify Bing via IndexNow: POST to `https://api.indexnow.org/indexnow` with host
  `urepthor.github.io`, key `e2cef0bd3742efcf51dd8827a4606de1`, keyLocation
  `https://urepthor.github.io/wristless/e2cef0bd3742efcf51dd8827a4606de1.txt`, and the changed URLs.
- Don't remove the `google-site-verification` meta tag from `docs/index.html`.
