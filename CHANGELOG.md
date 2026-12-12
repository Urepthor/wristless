# Changelog

All notable changes to Wristless are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html): while Wristless is at 0.x, a minor
release (0.**2**.0) adds features and may change behaviour, and a patch release (0.2.**1**) only fixes bugs.

Watch faces can declare the oldest version they work with in `face.toml` (`requires = "0.2"`).

## [Unreleased]

### Fixed

- Flip: light card colours no longer fade into a dark band at the top of each card.

## [0.10.0] - 2026-12-12

### Added
- **Timers and stopwatches.** Right-click a clock → **Timer & stopwatch**, or use **Settings →
  Timers & sounds**. Each clock can run one, and it keeps going through restarts and updates.
  - **Your own timers:** a name, how long (`25m`, `1h30m`, `90s`, `4:30`), their own sound, and
    optionally repeating by themselves. Tea, Break, Pasta, Focus and Hour to start with.
  - **Every built-in face draws them in its own style:** a kitchen-timer wedge on Classic, a
    draining ring on Rings, a comet on Solar, a hot-air balloon on Sky, an hourglass on Melty, a
    block-character bar on Terminal, mini flip cards on Flip, amber LEDs on Segment, a sticky note
    on Vibes, and more. Other faces show a small badge under the clock. Per clock you can choose
    the face's design, a badge under or above it, or nothing. Rings, Progress and Segment get a
    **Timer** colour.
  - **When a timer runs out,** the clock flashes and plays a sound until you click it: five
    built-in sounds made for Wristless (chime, bell, digital, marimba, soft), or your own .mp3 or
    .wav from the sounds folder. Choose the volume, how many times it plays and how long the clock
    flashes. Clocks that only show with the shortcut appear while their timer rings, but never over
    a fullscreen game. Sounds play through the system's own audio, so Wristless gained no audio code.
  - **Two new faces made for it:** **Focus**, a timer with its buttons on the clock (start your
    timers or a stopwatch, pause, add a minute, stop; choose which timers in Settings → Appearance),
    and **Chrono**, an analog stopwatch you click like a real one: the crown starts and pauses, the
    pushers reset and start a quick timer.
  - **Buttons on the clock:** click the timer on any built-in face to pause or resume it; the badge
    has pause/resume and stop buttons. Faces can add their own buttons (start a timer, add time,
    stop…) with an id like `wristless-start-Tea`.
  - **Keyboard shortcuts** of your choice for pause/resume, starting a stopwatch or one of your
    timers, adding time, starting over, stopping and dismissing. They work anywhere, even in
    fullscreen games, without taking focus.
  - **Connect it to anything:** a command run on every timer event, with the details in
    `WRISTLESS_*` environment variables; a `timers.json` file rewritten whenever a timer changes;
    and `wristless --timer start 25m | stopwatch | toggle | add 5m | reset | status` for hotkey
    tools, stream decks and scripts.
  - **For face makers:** `{timer}`, `{timer_state}`, `{timer_frac}`, `{timer_D1}`…`{timer_D4}`,
    `{timer_words}` and more, and clickable buttons (see FACES.md). The badge is a face too: put your own in a
    `timer-badge` folder in the faces folder. `wristless --render-face … --set NAME=VALUE` tries
    a face with any placeholder value.
  - A clock without a timer does no timer work at all; a running timer redraws once a second, like
    a face that shows seconds.

## [0.9.0] - 2026-12-12

### Added
- **Native version for Windows PCs with an ARM processor**, such as Snapdragon laptops:
  `Wristless-Setup-arm64.exe` and `Wristless-Portable-arm64.exe`. Before, Wristless ran on them
  through emulation. Already using Wristless on an ARM PC? Install the ARM version over it, or
  let it switch by itself at the update after this one (this update still comes as x64, because
  your current version doesn't know about ARM downloads yet).

### Fixed
- Windows: when Wristless was run as administrator, "Start with system" started it for every user
  of the PC, and uninstalling didn't remove that. It is now always for your account only.

## [0.8.0] - 2026-12-11

### Added
- **Fading when the mouse is over a clock**, per clock in the right-click or tray menu ("When the
  mouse is over it") or Settings → Behaviour:
  - **Fade out**: the clock turns see-through while the mouse is over it, so you can see what's
    behind it.
  - **Fade in**: the clock stays faded until the mouse is over it. Easy on OLED screens too.
  - Choose how faded (5–90%, 20% unless you change it) and whether it fades smoothly.
  - **Clicks go through while faded**: clicks reach whatever is underneath the faded clock. Hold
    **Ctrl** to make it solid again so you can drag it or right-click it; choose Ctrl, Shift or Alt
    (Option on a Mac) in Settings → Behaviour.
  - In `settings.toml`: `hover`, `faded_opacity`, `faded_click_through` and `fade_animation` per
    clock, and `grab_key`.
  - Works on Windows, macOS and Linux with X11. On Wayland, fading works but clicks can't go through
    a faded clock, because Wayland doesn't let apps see where the mouse is.

## [0.7.2] - 2026-12-11

### Fixed
- Windows: a floating clock disappeared whenever you clicked a window that filled its monitor, such
  as a snapped browser on a second monitor without a taskbar, or on any monitor with an auto-hiding
  taskbar. Wristless mistook it for a fullscreen game. Real fullscreen games, videos and
  presentations still hide clocks as before. Opening the emoji panel no longer hides them either.

## [0.7.1] - 2026-12-11

### Fixed
- Windows: a clock set to **Only show with the shortcut** stayed invisible when the shortcut was
  pressed. The same problem could leave a floating clock invisible after a fullscreen game closed, if
  Wristless had started while the game was running.

## [0.7.0] - 2026-12-04

### Added
- **Only show with the shortcut**: a clock can now stay hidden until you press the "show over
  everything" shortcut (**Ctrl+Alt+W** unless you changed it). Tap to show it and tap again to hide
  it, or hold the keys to see it only while held. Handy for keeping an OLED screen free of anything
  static. Switch it on per clock in the right-click or tray menu, or Settings → Behaviour
  (`only_with_shortcut` in `settings.toml`). Without a shortcut set, the clock just stays visible.

## [0.6.0] - 2026-12-02

### Added
- **Burn-in protection** for OLED screens: every clock moves by one pixel each minute, a few pixels at
  most, the "pixel shift" that OLED TVs and always-on watch screens use, so no edge of the clock stays
  on the same pixels for long. Off by default; switch it on in Settings → Behaviour or the tray menu
  (`burn_in_protection` in `settings.toml`).

## [0.5.0] - 2026-11-29

### Changed
- The Windows installer is now built into Wristless itself instead of using Inno Setup:
  `Wristless-Setup.exe` and `Wristless-Portable.exe` are the same program, and uninstalling runs
  Wristless too. This makes it possible to code-sign everything with a single signature, which
  Windows' Smart App Control needs before it lets an app run. Updating from 0.4 works as before.
- The Windows download is a little bigger (under 8 MB), because the program is no longer compressed
  inside a separate installer.
- The README and website now say clearly that the macOS and Linux versions are experimental.

## [0.4.0] - 2026-11-28

### Added
- **Show over everything shortcut**: press **Ctrl+Alt+W** to show every clock on top of all
  windows, including fullscreen and borderless games, without taking focus away from them (clicks
  pass through). Tap to switch the clocks on or off, or hold the keys to show them only while
  held. Change the keys, choose toggle-only or hold-only, or turn it off in Settings → Behaviour
  (`shortcut` and `shortcut_mode` in `settings.toml`). Settings warns if another program already
  uses the keys you pick. Works on Windows, macOS and Linux with X11 (not yet on Wayland).

## [0.3.0] - 2026-11-28

### Added
- **Automatic update checks**: about 30 seconds after starting and then once a day, Wristless asks
  GitHub which version is the newest. Nothing about you is sent. It **never shows a popup**: when an
  update is available, an "Update to …" item appears at the top of the right-click and tray menus,
  with a "What's new" link.
- **One-click updates**: the Windows installer version installs the update silently and restarts,
  the portable exe and Linux AppImage replace themselves and restart, and macOS and Linux packages
  open the download page. Every download is checked against the SHA-256 fingerprint GitHub
  publishes before it's used. If something goes wrong, the menu says so and offers to try again.
- Settings → About: turn automatic checks on or off, "Check now", and "Update now".
- `wristless --check-update`.

### Changed
- The website's FAQ no longer invites pull requests.
- The README, website and FAQ now describe the update check, the only time Wristless goes online.

## [0.2.0] - 2026-11-28

### Added
- **Logic in watch faces**: `{if …}` / `{elif …}` / `{else}` / `{end}` blocks, inline `{= expression}`
  values, and your own named values in a `[computed]` section of `face.toml`. Expressions support
  arithmetic, comparisons, `and`/`or`/`not`, `condition ? a : b`, and functions such as `mix()`
  (blends colours), `pick()`, `pad()`, `until()` / `since()` for countdowns and `duration()`.
  It's all evaluated safely: no loops, and no access to anything outside the clock's own values.
- **Nine new built-in faces**: Segment (7-segment LEDs), Binary, Solar (the planets and the Moon
  in their real current positions), Progress (day/week/month/year), Vibes, Weekend, Melty,
  Sky (day, sunset and night with the real moon phase) and Countdown (to any date you set).
- New placeholders: planet and Moon positions, `{moon_phase}`, `{year_pct}` and other progress
  values, `{weekend_in}`, `{vibe}`, `{hour24}` / `{minute}` / `{second}` / `{wday}` / `{unix}`,
  and once-a-minute hand angles `{hour_deg_m}` / `{min_deg_m}`. New modifiers `|seg_a`…`|seg_g`
  (7-segment digits) and `|bit0`…`|bit3` (binary).
- `requires = "0.2"` in `face.toml`: faces that need a newer Wristless say so clearly.
- **Bring back to center** for clocks that end up out of reach: in the tray menu, the right-click
  menu, Settings → Behaviour, or `wristless --bring-back`.
- **Make an editable copy** in Settings → Watch face, plus a friendly guide to making faces by hand
  (`HOW-TO-MAKE-FACES.md`, also placed in the faces folder).
- Wristless adds itself to the Start menu, so Windows Search finds it. The Linux AppImage and
  tarball add a menu entry.
- `wristless --reference` lists every placeholder and function; `--render-face` accepts `--date`.
- `CHANGELOG.md`, and release notes generated from it.

### Changed
- Fullscreen games, videos and presentations: detection now also covers **borderless windowed**
  games and works **per monitor**. Floating clocks on that monitor hide (or become click-through if
  hiding is turned off), pinned clocks there are left completely alone and pause their redraws,
  and clocks no longer move when a game changes the screen resolution.
- Right-click and tray menus follow the Windows light/dark theme, live.
- Clocks always stay fully on screen, within the area not covered by the taskbar: at startup,
  after resizing, after being dropped partly off screen, and when monitors change. A clock that
  was removed and added again comes back with its face and settings.
- Faces draw about twice as fast; analog faces without a second hand can redraw just once a minute.
- The installer puts a single "Wristless" entry directly in the Start menu.

### Fixed
- Windows: a clock was cut off after changing its size.
- Windows: a clock could take focus when it reappeared or when an option was toggled, which could
  minimise a fullscreen game.

## [0.1.0] - 2026-11-28

First release.

### Added
- A tiny desktop clock for Windows (with macOS and Linux previews), written in Rust: about 4 MB
  of memory and close to 0% CPU.
- Two modes: pinned to the desktop (stays visible with Win+D) or floating always on top. Drag to
  move, lock in place, or make clicks pass through.
- Seven built-in watch faces: Pill, Mono, Classic, Rings, Flip, Words and Terminal.
- Watch faces as two small text files (`face.svg` with `{placeholders}` and `face.toml`), hot
  reloading, and a guide for AI-made faces (`FACES.md`) with a one-click "Copy AI prompt".
- Settings window (separate process): time and date formats, time zones, labels, colours, size,
  multiple clocks, start with the system, hide during fullscreen apps.
- Tray / menu-bar icon and right-click menus.
- `wristless --check-face` and `--render-face`.
- Installers: Windows setup and portable exe, macOS universal `.dmg`, Linux AppImage and `.deb`.

[Unreleased]: https://github.com/Urepthor/wristless/compare/v0.10.0...HEAD
[0.10.0]: https://github.com/Urepthor/wristless/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/Urepthor/wristless/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/Urepthor/wristless/compare/v0.7.2...v0.8.0
[0.7.2]: https://github.com/Urepthor/wristless/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/Urepthor/wristless/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/Urepthor/wristless/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/Urepthor/wristless/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Urepthor/wristless/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Urepthor/wristless/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Urepthor/wristless/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Urepthor/wristless/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Urepthor/wristless/releases/tag/v0.1.0
