<p align="center"><img src="assets/icons/icon-128.png" width="96" alt="Wristless icon"></p>

<h1 align="center">Wristless</h1>

<p align="center"><b>A tiny desktop clock widget for Windows 10 and 11, with experimental macOS and Linux versions.</b><br>
Pin it to your desktop or float it on top of everything, pick one of 18 watch faces or have an AI design you a new one, and run timers and stopwatches right on the clock.</p>

<p align="center">
  <a href="https://github.com/Urepthor/wristless/releases/latest"><b>⬇ Download</b></a> ·
  <a href="https://urepthor.github.io/wristless/">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#make-your-own-watch-face">Make your own face</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="CHANGELOG.md">What's new</a>
</p>

<p align="center">
  <img src="docs/faces/classic.png" height="130" alt="Classic analog desktop clock face">
  <img src="docs/faces/flip.png" height="130" alt="Flip clock desktop widget">
  <img src="docs/faces/sky.png" height="130" alt="Sky face: a landscape that follows the time of day">
  <br>
  <img src="docs/faces/segment.png" height="90" alt="7-segment LED digital clock">
  <img src="docs/faces/timer-focus.png" height="130" alt="Focus face: a Pomodoro focus timer with buttons on the clock">
  <img src="docs/faces/solar.png" height="130" alt="Solar face: the planets where they really are right now">
</p>

## Why Wristless?

- **Two modes:** *pinned to the desktop* (it stays behind your windows, like part of the wallpaper, and stays visible when you press Win+D) or *always on top* (a small clock you can drag anywhere).
- **Extremely light:** about **4 MB of memory** and close to **0% CPU**. Wristless only wakes up when the display needs to change. No browser engine, no runtime, nothing to install alongside it.
- **Easy to install:** a single small download on Windows, a normal app on macOS, an AppImage on Linux (macOS and Linux are experimental).
- **18 watch faces:** analog, [flip clock](https://urepthor.github.io/wristless/flip-clock/), 7-segment LEDs, binary, words, the live solar system, a day-and-night sky, countdowns and more. Every face can be recoloured.
- **Watch faces are just two small text files**, so you, or [any AI chatbot](https://urepthor.github.io/wristless/ai-watch-faces/), can make new ones in minutes. Faces can even make decisions: a sun by day and a moon at night, your own phrases for every hour, countdowns to anything.
- **[Timers and stopwatches](https://urepthor.github.io/wristless/desktop-timer-stopwatch/):** Pomodoro and focus timers, tea and kitchen timers, drawn by the face itself, with alarm sounds (or your own MP3s), keyboard shortcuts and buttons on the clock. [More below](#timers-and-stopwatches).
- Several clocks at once (for example one per time zone), click-through mode, and it hides automatically during fullscreen games and videos.
- **[Burn-in protection for OLED screens](https://urepthor.github.io/wristless/oled-desktop-clock/):** an optional, unnoticeable one-pixel-per-minute shift, as OLED TVs and always-on watch screens do.
- **[Check the time mid-game](https://urepthor.github.io/wristless/clock-overlay-for-games/):** press **Ctrl+Alt+W** (you can change it) to show your clocks over any fullscreen or borderless game without leaving it. Tap to switch them on and off, or hold to show them only while held. You can even keep a clock hidden until you press it.
- Free, open source, and private: no account and no telemetry. Updates are one click from the menu, and never pop up.

**Guides:** [Desktop clock for Windows 11](https://urepthor.github.io/wristless/windows-11-desktop-clock/) · [Flip clock](https://urepthor.github.io/wristless/flip-clock/) · [Desktop timer & stopwatch](https://urepthor.github.io/wristless/desktop-timer-stopwatch/) · [Clock over fullscreen games](https://urepthor.github.io/wristless/clock-overlay-for-games/) · [OLED-safe clock](https://urepthor.github.io/wristless/oled-desktop-clock/) · [Design a face with AI](https://urepthor.github.io/wristless/ai-watch-faces/)

## Install

> **Note:** Windows is the main platform. The **macOS and Linux versions are experimental**: they get less testing, and some features work differently or are missing (see the notes below). If something doesn't work, please [open an issue](https://github.com/Urepthor/wristless/issues).

### Windows (10 and 11)

1. Download **[Wristless-Setup.exe](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-Setup.exe)**.
2. Double-click it and click **Install**. No administrator rights are needed.
3. The clock appears in the top-right corner of your screen, and a ◷ icon appears in the system tray. Later, just type **Wristless** in Windows Search or the Start menu to open it again.

> **"Windows protected your PC"?** This message appears for new apps that aren't code-signed yet. Click **More info** → **Run anyway**. Wristless is open source, so you can read every line of code here.

> **"An Application Control policy has blocked this file" (error 4551)?** That's **Smart App Control**, a Windows 11 feature that only runs apps with a known reputation or a code signature. Wristless isn't code-signed yet, so it can't run on PCs where Smart App Control is switched on, and there's no per-app exception. On a work or school PC, the block comes from your organisation's IT policy instead, so ask them.

Prefer no installer? Download **[Wristless-Portable.exe](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-Portable.exe)** and just run it.

**PC with an ARM processor** (such as a Snapdragon laptop)? Use **[Wristless-Setup-arm64.exe](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-Setup-arm64.exe)** or **[Wristless-Portable-arm64.exe](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-Portable-arm64.exe)**. The regular download works too, but runs slower through emulation; it switches to the ARM version by itself when it updates.

To uninstall: **Settings → Apps → Installed apps → Wristless → Uninstall**.

### macOS (experimental; 11 Big Sur or newer, Intel and Apple Silicon)

1. Download **[Wristless-macOS.dmg](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-macOS.dmg)**.
2. Open it and drag **Wristless** into **Applications**.
3. Open Wristless from Applications. The clock appears, along with a ◷ icon in the menu bar.

> **"Wristless can't be opened" / "Apple could not verify…"?** The app isn't notarized by Apple yet. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**. If you're comfortable with Terminal, `xattr -dr com.apple.quarantine /Applications/Wristless.app` does the same.

### Linux (experimental; x86-64)

- **Any distribution:** download **[Wristless-x86_64.AppImage](https://github.com/Urepthor/wristless/releases/latest/download/Wristless-x86_64.AppImage)**, make it executable (right-click → Properties → *Allow executing*, or `chmod +x Wristless-x86_64.AppImage`) and double-click it.
- **Debian / Ubuntu / Mint:** download **[wristless_amd64.deb](https://github.com/Urepthor/wristless/releases/latest/download/wristless_amd64.deb)** and open it, or run `sudo apt install ./wristless_amd64.deb`.

> **Linux notes:**
> - The tray icon needs a "StatusNotifier" tray. KDE, XFCE, Cinnamon and Ubuntu have one built in. On plain GNOME, install the *AppIndicator and KStatusNotifierItem Support* extension.
> - On **GNOME with Wayland**, the desktop doesn't let apps keep a window on top or pin it below other windows. Wristless works fully on X11 sessions and on KDE.
> - Right-click menus on the clock itself aren't available on Linux yet. Use the tray icon menu, which has the same options for every clock.

## Using Wristless

- **Move** a clock: drag it. Clocks remember their face, size and position. If a monitor is unplugged or a clock ends up off screen, Wristless moves it back into view automatically.
- **Options:** right-click a clock (Windows and macOS), or use the tray / menu-bar icon. From there you can switch between *Always on top* and *Pin to desktop*, change the watch face or size, lock it, add more clocks, open Settings, or quit.
- **Settings window:** double-click the tray icon, choose **Settings…**, or start Wristless a second time. Changes apply instantly.
- **Click-through** makes clicks pass straight through the clock to whatever is underneath. To undo it, use **Unlock all clocks** in the tray menu.
- **Updates:** about once a day Wristless checks GitHub for a new version. When there is one, **Update to …** appears at the top of the right-click and tray menus. There are no popups. One click updates and restarts it. You can turn the check off in **Settings → About**.
- **Timers and stopwatches:** right-click a clock → **Timer & stopwatch**. Every built-in face draws them in its own style (a kitchen-timer wedge on Classic, a comet on Solar, an hourglass on Melty…); other faces get a small badge. When a timer runs out the clock flashes and plays a sound until you click it. More below.
- **Lost a clock?** Choose **Bring all clocks back to center** in the tray menu, click the same button in **Settings → Behaviour**, or run `wristless --bring-back`. Every clock moves to the middle of your main display.

<p align="center"><img src="docs/settings.png" width="560" alt="The Settings window"></p>

## Timers and stopwatches

Start one from a clock's right-click menu (**Timer & stopwatch**), from **Settings → Timers & sounds**, or from the command line. Each clock can run one, and they keep going when Wristless restarts or updates.

- **Your own timers:** name them, set how long (`25m`, `1h30m`, `90s`, `4:30`), give each its own sound, and let them repeat by themselves.
- **How it shows,** per clock: drawn by the face (every built-in face has its own design), a badge under or above the clock, or not at all. Rings, Progress and Segment have their own **Timer** colour in Settings → Appearance.
- **When a timer runs out,** the clock flashes and plays a sound: built-in chime, bell, digital, marimba or soft (made for Wristless, free to use), or your own **.mp3 or .wav**: put it in the sounds folder (Settings → Timers & sounds → Open sounds folder). Choose the volume, how many times it plays, and how long the clock flashes. Click the clock to stop it. Clocks that only show with the shortcut pop up while their timer rings, but never over a fullscreen game.
- **Buttons on the clock:** click the timer on any built-in face to pause or resume it; the badge has pause/resume and stop buttons. Your own faces (and your own badge) can have any buttons you like, even a "start Focus" button that's always there: see [FACES.md](assets/FACES.md#timers-and-stopwatches).
- **Keyboard shortcuts** (Settings → Timers & sounds): give any of pause/resume, start a stopwatch, start one of your timers, add time, start over, stop or dismiss its own keys. They work anywhere, even in fullscreen games, without taking focus. None are set until you choose keys, so they never clash with your other programs.
- **Cost:** a clock without a timer does no timer work at all. A running timer redraws once a second, like a face that shows seconds.

### Connect timers to anything

- **A command on every event:** set `timer_command` (Settings → Timers & sounds → Connect other apps). It runs when a timer or stopwatch starts, pauses, resumes, gets more time, rings or stops, with the details in environment variables: `WRISTLESS_EVENT` (`start`, `pause`, `resume`, `add`, `done`, `stop`), `WRISTLESS_CLOCK`, `WRISTLESS_KIND` (`timer` or `stopwatch`), `WRISTLESS_LABEL`, `WRISTLESS_SECONDS` (left or counted) and `WRISTLESS_TOTAL`. Flash a smart light, post to a webhook, pause your music, log your focus time:
  ```toml
  timer_command = 'curl -s -d "%WRISTLESS_LABEL% %WRISTLESS_EVENT%" https://ntfy.sh/my-timers'   # Windows
  timer_command = 'curl -s -d "$WRISTLESS_LABEL $WRISTLESS_EVENT" https://ntfy.sh/my-timers'     # macOS, Linux
  ```
- **A status file:** `timers.json` next to `settings.toml` holds every timer, rewritten only when something changes. Running timers carry `ends_at` (stopwatches `started_at`) as a Unix time, so status bars and scripts can count down by themselves. `wristless --timer status` prints it.
- **Control from anywhere** (hotkey tools, stream decks, scripts):
  ```sh
  wristless --timer start 25m --label Focus     # a duration, or the name of one of your timers: --timer start Tea
  wristless --timer stopwatch
  wristless --timer toggle                      # pause / resume (or dismiss a ringing timer)
  wristless --timer add 5m
  wristless --timer reset                       # also: pause, resume, dismiss; add --clock c2 for another clock
  ```

## Built-in watch faces

| | | |
|:-:|:-:|:-:|
| <img src="docs/faces/pill.png" height="44"><br>**Pill** | <img src="docs/faces/mono.png" height="110"><br>**Mono** | <img src="docs/faces/classic.png" height="130"><br>**Classic** |
| <img src="docs/faces/rings.png" height="130"><br>**Rings** | <img src="docs/faces/flip.png" height="110"><br>**Flip** | <img src="docs/faces/words.png" height="110"><br>**Words** |
| <img src="docs/faces/terminal.png" height="90"><br>**Terminal** | <img src="docs/faces/segment.png" height="90"><br>**Segment**: 7-segment LEDs | <img src="docs/faces/binary.png" height="130"><br>**Binary** |
| <img src="docs/faces/solar.png" height="200"><br>**Solar**: the planets where they really are right now | <img src="docs/faces/progress.png" height="130"><br>**Progress**: how much of the day, week, month and year is gone | <img src="docs/faces/melty.png" height="130"><br>**Melty**: time is melting |
| <img src="docs/faces/vibes.png" height="120"><br>**Vibes**: "Coffee o'clock", "Food coma"… | <img src="docs/faces/weekend.png" height="110"><br>**Weekend**: the only countdown that matters | <img src="docs/faces/sky.png" height="130"><br>**Sky**: sun by day, sunsets, and the real moon phase at night |
| <img src="docs/faces/countdown.png" height="110"><br>**Countdown**: to any date you set in Settings | <img src="docs/faces/focus.png" height="110"><br>**Focus**: a timer with buttons right on the clock | <img src="docs/faces/chrono.png" height="150"><br>**Chrono**: an analog stopwatch: click the crown and pushers |

Every face can be recoloured in **Settings → Appearance**. The Solar face calculates the real positions of the planets and the Moon on your computer, using NASA JPL's orbital elements; it's accurate to about a degree, with no internet needed.

## Make your own watch face

### With AI

A watch face is a folder containing two small text files: `face.svg` (the design, as an ordinary SVG image with placeholders like `{time}`) and `face.toml` (its name and colour options). AI chatbots are very good at this, and a cheap, fast model is plenty.

1. Open **Settings → Watch face** and click **Copy AI prompt**.
2. Paste it into ChatGPT, Claude, Gemini or any other AI. Replace `<DESCRIBE YOUR WATCH FACE HERE>` with what you want, for example *"a retro 80s sunset with a big neon-pink time"*.
3. The AI replies with two files. Click **Open faces folder**, create a new folder (for example `sunset`), and save the files in it as `face.toml` and `face.svg`.
4. Your face appears in Wristless right away. If something is wrong, the clock shows a red message explaining what; paste it back to the AI and ask it to fix the face.

The full format is described in **[FACES.md](assets/FACES.md)**. The same file is in your faces folder, ready to hand to an AI.

### By hand

No AI or programming needed: if you can edit a text file, you can make a face.

1. Open **Settings → Watch face**, pick a face you like, and click **Make an editable copy**.
2. Open `face.svg` in the new folder with any text editor (Notepad is fine), change a colour, size or text, and save.
3. The clock updates within a second.

The friendly step-by-step guide **[HOW-TO-MAKE-FACES.md](assets/HOW-TO-MAKE-FACES.md)** walks you through building a face from scratch: placeholders, analog hands, progress rings, colour options, **conditions and your own phrases** (`{if hour24 < 12}…{else}…{end}`), countdowns, fonts, designing in Inkscape or Figma, and fixing common mistakes. It's also in your faces folder, and in Settings under **How to make faces by hand**.

**For AI coding agents and power users:**

```sh
wristless --faces-dir                                    # where faces live
wristless --bring-back                                   # move all clocks to the middle of the main display
wristless --timer start 25m                              # timers and stopwatches, see above
wristless --reference                                    # every placeholder and function a face can use
wristless --check-face my-face                           # lists any problems
wristless --render-face my-face preview.png --time 10:09:30   # renders a PNG preview
wristless --render-face my-face t.png --set timer_state=running --set timer=4:59   # try any placeholder value
```

Faces folder locations:
- **Windows:** `%APPDATA%\Wristless\faces`
- **macOS:** `~/Library/Application Support/Wristless/faces`
- **Linux:** `~/.config/wristless/faces`

Made a face you love? Share it with a pull request that adds it to `assets/faces/`!

## Settings file

Everything in the Settings window is stored in a plain text file, `settings.toml`, next to the faces folder. You can edit it by hand, and Wristless picks up changes within a second.

```toml
start_with_system = true
hide_when_fullscreen = true
burn_in_protection = false  # OLED screens: shift every clock a pixel each minute
shortcut = "Ctrl+Alt+W"   # shows every clock over everything; "" turns it off
shortcut_mode = "tap-or-hold"   # "tap-or-hold", "toggle" or "hold"
grab_key = "ctrl"         # "ctrl", "shift" or "alt": hold to grab a faded clock that lets clicks through
timer_command = ""        # run on every timer event (see "Connect timers to anything")

[alarm]                   # when a timer runs out
sound = "chime"           # chime, bell, digital, marimba, soft, a file in the sounds folder, a full path, or "none"
volume = 80
plays = 3                 # how many times the sound plays; 0 = until you dismiss it
every = 4                 # seconds between plays
flash_for = 600           # seconds the clock flashes; 0 = until you click it
show_hidden_clocks = true # show clocks that only appear with the shortcut while their timer rings

[[timer]]                 # your timers, in menu order
name = "Tea"
duration = "3m"           # 25m, 1h30m, 90s, 4:30…
sound = ""                # empty = the [alarm] sound
repeat = false            # start again by itself when it runs out

[[timer_key]]             # keyboard shortcuts for timers
keys = "Ctrl+Alt+T"       # empty = not set
action = "toggle"         # toggle (pause/resume, or start a stopwatch), stopwatch, start, add, restart, reset, dismiss
what = ""                 # start: one of your timers or a duration ("Tea", "25m"); add: how much ("1m")
clock = ""                # empty = the clock with a timer, or the first clock

[[clock]]
face = "classic"
mode = "desktop"          # "desktop" (pinned) or "floating" (always on top)
show = "both"             # "both", "time" or "date"
hour_format = "24h"       # "24h" or "12h"
seconds = false
date_format = "short"     # short, long, dmy, mdy, iso, or a pattern like "%A %e %B"
timezone = ""             # empty = your computer's time zone, or e.g. "Asia/Tokyo"
label = ""
scale = 1.0
background_opacity = 0.8
locked = false
click_through = false
hover = "none"            # "none", "fade-out" (fades while the mouse is over it) or "fade-in" (faded until then)
faded_opacity = 0.2       # how opaque it is while faded
faded_click_through = false  # true = clicks go through while faded
fade_animation = true
only_with_shortcut = false  # true = hidden until you press the shortcut
timer_display = "face"    # "face" (the face draws it, or the badge if it can't), "badge", "badge-above" or "off"

[clock.vars]              # colour overrides for this face
accent = "#ff6a3d"
```

Add another `[[clock]]` block for each extra clock. Set the environment variable `WRISTLESS_CONFIG_DIR` to keep settings somewhere else, for example on a USB stick.

## FAQ

**How light is it, really?** On Windows 11, two clocks that both redraw every second used 0.16% of one CPU core and 3.5 MB of memory, as shown by Task Manager. A digital clock without seconds redraws only once a minute. The Settings window is a separate program that exits completely when you close it.

**Why is the download so small?** Wristless is written in Rust and draws faces with [resvg](https://github.com/linebender/resvg). There's no embedded web browser, unlike apps built with Electron or Tauri.

**Will it get in the way of games?** No. Wristless never takes keyboard or mouse focus. When a game, video or presentation goes fullscreen (exclusive or borderless) on a screen, floating clocks on that screen hide and pinned clocks there pause, so they use no CPU. Your other screens aren't affected. If you turn hiding off in Settings, floating clocks stay visible but clicks pass straight through them.

**Can a clock burn into my OLED screen?** A clock that never moves is the classic burn-in risk on OLED and plasma screens. Turn on **Burn-in protection** in **Settings → Behaviour** (or the tray menu): each clock then moves by one pixel every minute, a few pixels at most, the same "pixel shift" OLED TVs and always-on watch screens use. You won't notice it, but no edge of the clock stays on the same pixels for long. A darker face and a lower background opacity reduce wear further, and for no wear at all, set a clock to **Only show with the shortcut** so it appears only when you press **Ctrl+Alt+W**. Your monitor's own pixel shift and panel care features help too.

**How do I see the time while playing?** Press **Ctrl+Alt+W**. Every clock appears on top of the game, and clicks pass through it, so the game keeps focus. With the standard setting, a quick tap switches the clocks on until you tap again, and holding the keys shows them only while held. Change the keys or choose toggle-only or hold-only in **Settings → Behaviour**. A few older games that use true exclusive fullscreen can't show anything on top of them; switching the game to borderless or windowed fullscreen fixes that.

**Does it connect to the internet?** Only to check for updates: about once a day it asks GitHub which version is the newest. Nothing about you is sent, there are no accounts and no tracking, and you can turn the check off in **Settings → About**. If a new version exists, an "Update to …" item appears in the right-click and tray menus (never a popup); one click downloads it, checks its fingerprint, installs it and restarts Wristless.

**Can a downloaded watch face harm my computer?** Faces are rendered as images. Scripts, web content and remote files are ignored, so a face can't run code.

**Where are my settings?** In the folder above the faces folder (see [the locations above](#make-your-own-watch-face)). To reset everything, quit Wristless and delete that folder.

## Build from source

Install [Rust](https://rustup.rs), then run:

```sh
git clone https://github.com/Urepthor/wristless
cd wristless
cargo run --release
```

No other system libraries are needed on Windows, macOS or Linux.

How the code is organised: almost everything is shared between platforms (`src/clock.rs`, `template.rs`, `face.rs`, `render.rs`, `host.rs`, `menu.rs`, `settings_ui.rs`). The only platform-specific part is how the finished pixels reach the screen: `src/platform/windows.rs` uses a native per-pixel transparent window, and `src/platform/gl.rs` uses a tiny OpenGL texture on macOS and Linux.

## Versions and releases

Wristless uses [semantic versioning](https://semver.org): while it's at 0.x, a minor release (0.**2**.0) adds features and a patch release (0.2.**1**) only fixes bugs. Every change is listed in **[CHANGELOG.md](CHANGELOG.md)**, and each release has its own page with downloads on the [Releases](https://github.com/Urepthor/wristless/releases) page. Watch faces can declare the oldest Wristless they need with `requires = "0.2"` in `face.toml`.

To publish a release (maintainers):

1. Move the notes under `## [Unreleased]` in `CHANGELOG.md` into a new `## [X.Y.Z] - YYYY-MM-DD` section, and update the links at the bottom.
2. Set `version = "X.Y.Z"` in `Cargo.toml`, run `cargo build` (this updates `Cargo.lock`), and commit.
3. Tag and push: `git tag -a vX.Y.Z -m "Wristless X.Y.Z" && git push origin vX.Y.Z`.

GitHub Actions then checks that the tag, `Cargo.toml` and `CHANGELOG.md` agree, builds the installers for every platform, and publishes the release with the changelog section as its notes.

## Privacy

Wristless doesn't collect, store or send any personal information. There are no accounts, no analytics and no telemetry. The only network request it makes on its own is the update check: about once a day it asks GitHub's public API which release is the newest (GitHub sees an ordinary web request from your IP address, as with any website; see [GitHub's privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)). You can turn the check off in **Settings → About**. Downloading an update happens only when you click **Update**. Your settings and watch faces stay on your computer.

## Code signing policy

The Windows downloads are **not code-signed yet**. Wristless plans to sign them through [SignPath Foundation](https://signpath.org)'s free program for open-source projects once the project qualifies. This policy describes how signing will work then.

- Committers and reviewers: [Urepthor](https://github.com/Urepthor)
- Approvers: [Urepthor](https://github.com/Urepthor)

Only programs built by this repository's [GitHub Actions release workflow](.github/workflows/release.yml) from the published source code will be signed, and every signing request will be approved by hand. See [Privacy](#privacy) for what Wristless does and doesn't send over the network.

## License

[MIT](LICENSE). Free to use, change and share.
