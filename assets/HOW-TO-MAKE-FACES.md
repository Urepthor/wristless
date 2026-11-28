# How to make a Wristless watch face by hand

No AI needed and no programming. If you can edit a text file, you can make a watch face. This guide starts with the easiest way and works up to building your own from scratch.

> In a hurry? `FACES.md` in this folder is the short technical reference (the same text the AI gets).

---

## 1. What a watch face is

A watch face is a **folder** in your faces folder containing two text files:

| File | What it does |
|---|---|
| `face.svg` | The design: an ordinary SVG image (a vector drawing written as text). |
| `face.toml` | The face's name, plus colour options that appear in **Settings → Appearance**. |

Inside `face.svg` you write **placeholders** such as `{time}` or `{weekday}`. Wristless swaps them for the real values and redraws the clock whenever they change.

**Where is the faces folder?** Right-click a clock (or use the tray icon) and choose **Open faces folder…**. The usual locations:
- Windows: `%APPDATA%\Wristless\faces`
- macOS: `~/Library/Application Support/Wristless/faces`
- Linux: `~/.config/wristless/faces`

**Which editor?** Any plain-text editor: Notepad, TextEdit (in plain-text mode), VS Code, Notepad++, gedit… Avoid Word, which adds formatting.

---

## 2. The quickest start: change an existing face

1. Open **Settings → Watch face**, select the face you like most, and click **Make an editable copy**.
   A new folder such as `classic-copy` appears in your faces folder, and your clock switches to it.
2. Open that folder and open `face.svg` in your text editor.
3. Change something and **save**. For example, change `font-size="58"` to `font-size="70"`, or change a colour from `#ff6a3d` to `#00aaff`.
4. **The clock updates within a second.** No restart needed.

That's the whole workflow: edit, save, look, repeat. If you break something, the clock shows a small red message saying what's wrong, and your previous version is just an undo (Ctrl+Z) away.

---

## 3. Build a face from scratch, step by step

Let's make this simple digital clock, about 300 × 120 pixels:

```
╭──────────────────────────╮
│          14:32           │
│      SATURDAY 28 NOV     │
╰──────────────────────────╯
```

**Step 1. Create the folder.** In the faces folder, make a new folder called `my-first-face`. Use lowercase with no spaces; the folder name is the face's id.

**Step 2. Create `face.toml`** in that folder:

```toml
name = "My first face"
author = "Your name"

[vars]
bg = { type = "color", default = "#1b2030", label = "Background" }
fg = { type = "color", default = "#ffffff", label = "Text" }
```

This names the face and creates two colour options, `bg` and `fg`, which you'll use in the drawing. They also appear as colour pickers in Settings.

**Step 3. Create `face.svg`**, starting with an empty canvas:

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120" viewBox="0 0 300 120">
</svg>
```

- `width` and `height` set the clock's size in pixels at 100%.
- `viewBox="0 0 300 120"` says the drawing's coordinates run from 0 to 300 across and 0 to 120 down. Keep these numbers the same as `width` and `height`.
- Coordinates start at the **top-left corner** (0,0). `x` grows to the right, and `y` grows **downwards**.

At this point Wristless shows nothing, because the canvas is fully transparent. Your face now appears in **Settings → Watch face**, and you can select it there.

**Step 4. Add a background.** Put this line between the `<svg>` and `</svg>` lines:

```svg
  <rect width="300" height="120" rx="20" fill="{bg}" fill-opacity="{bg_opacity}"/>
```

- `rect` is a rectangle. `rx="20"` rounds its corners.
- `fill="{bg}"` uses the Background colour from your `face.toml`.
- `fill-opacity="{bg_opacity}"` hooks up the **Background** slider in Settings, so people can make it see-through.

**Step 5. Add the time:**

```svg
  <text x="150" y="68" text-anchor="middle" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="52" font-weight="300" fill="{fg}">{time}</text>
```

- `x="150"` with `text-anchor="middle"` centres the text horizontally (150 is half of 300).
- `y` is the text's **baseline**, the line the letters sit on, not its top edge.
- `{time}` follows the user's settings (12 or 24 hours, with or without seconds).
- `font-family` is a list: the first installed font wins, so add a few fallbacks.

**Step 6. Add the date:**

```svg
  <text x="150" y="98" text-anchor="middle" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="14" letter-spacing="2" fill="{fg}" fill-opacity="0.7">{weekday|upper} {day} {mon|upper}</text>
```

`|upper` turns the value into capitals, so `Saturday` becomes `SATURDAY`.

**The finished `face.svg`:**

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120" viewBox="0 0 300 120">
  <rect width="300" height="120" rx="20" fill="{bg}" fill-opacity="{bg_opacity}"/>
  <text x="150" y="68" text-anchor="middle" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="52" font-weight="300" fill="{fg}">{time}</text>
  <text x="150" y="98" text-anchor="middle" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="14" letter-spacing="2" fill="{fg}" fill-opacity="0.7">{weekday|upper} {day} {mon|upper}</text>
</svg>
```

You've made a watch face. 🎉

---

## 4. The placeholders you'll use most

| Write this | You get | Notes |
|---|---|---|
| `{time}` | `14:32` or `2:32 PM` | Follows the user's settings. The best choice for text clocks. |
| `{date}` | `Sat 28 Nov 2026` | Follows the user's date-format setting. |
| `{hour}` `{mm}` `{ss}` | `14` `32` `07` | Hour (per the 12/24h setting), minutes, seconds. |
| `{ampm}` | `PM` | Only in 12-hour mode; empty in 24-hour mode. |
| `{weekday}` `{wd}` | `Saturday` `Sat` | |
| `{day}` `{month}` `{mon}` `{yyyy}` | `28` `November` `Nov` `2026` | |
| `{label}` | `Tokyo` | A label the user types in Settings (handy for world clocks). |
| `{H1}{H2}:{M1}{M2}` | `1` `4` : `3` `2` | Single digits, e.g. for flip-clock cards. |
| `{words_rel}` `{words_hour}` | `twenty past` `two` | Time in words. |
| `{blink}` | `1`, `0`, `1`… | Alternates every second, e.g. `opacity="{blink}"` for a blinking colon. |
| `{year_pct}` `{week_frac}` | `90` `0.77` | How much of the year / week is done (also day, month). |
| `{weekend_in}` | `in 2d 6h 12m` | Countdown to the weekend. |
| `{vibe}` | `Coffee o'clock` | A funny phrase for the time of day. |
| `{moon_phase}` | `Waxing gibbous` | Today's moon phase. |

Change a value's case with `{month|upper}` or `{weekday|lower}`.

The complete list is in `FACES.md`. Anything that isn't a known placeholder is left exactly as written, so a typo like `{tiem}` shows up literally on the clock and is easy to spot.

---

## 5. Analog hands

Hands are easy once you know the trick:

1. **Draw each hand pointing straight up** (at 12 o'clock).
2. **Rotate it around the centre of the dial** using a placeholder angle.

For a dial centred at (110, 110):

```svg
<!-- hour hand: short and thick -->
<g transform="rotate({hour_deg} 110 110)">
  <rect x="106" y="60" width="8" height="55" rx="4" fill="#222"/>
</g>
<!-- minute hand: long and thin -->
<g transform="rotate({min_deg} 110 110)">
  <rect x="107.5" y="30" width="5" height="85" rx="2.5" fill="#222"/>
</g>
<!-- second hand -->
<g transform="rotate({sec_deg} 110 110)">
  <rect x="109.2" y="24" width="1.6" height="100" fill="#d8432f"/>
</g>
```

`rotate(angle cx cy)` turns everything inside the `<g>` group by `angle` degrees around the point (cx, cy). The hour and minute hands creep forward smoothly, a tiny bit every second, just like a real watch.

**No second hand?** Use `{hour_deg_m}` and `{min_deg_m}` instead. The hands then move once a minute, and the clock only redraws once a minute, which uses even less power.

**Tick marks:** draw one tick at 12 o'clock with an `id`, then reuse it rotated:

```svg
<defs><rect id="tick" x="108.5" y="14" width="3" height="12" fill="#222"/></defs>
<use href="#tick"/>
<use href="#tick" transform="rotate(30 110 110)"/>
<use href="#tick" transform="rotate(60 110 110)"/>
<!-- …and so on, every 30 degrees, for 12 hour marks -->
```

---

## 5b. Fun extras: 7-segment digits, binary and planets

**7-segment digits** (like an alarm clock): draw the seven segments of one digit, then switch each on or off with `{H1|seg_a}` … `{H1|seg_g}`, which give 1 (lit) or 0. The segments are a = top, b = top right, c = bottom right, d = bottom, e = bottom left, f = top left, g = middle:

```svg
<polygon points="9,0 31,0 35,4 31,8 9,8 5,4" fill="red" fill-opacity="{H1|seg_a}"/>
```

**Binary clocks:** `{S2|bit0}` … `{S2|bit3}` give the 1, 2, 4 and 8 bits of a digit (1 or 0).

**The real solar system:** `{earth_deg}`, `{mars_deg}` and so on give each planet's real position around the Sun. Draw the planet to the right of the Sun, then rotate it (`*-1` makes it turn counter-clockwise, the way planets orbit):

```svg
<g transform="rotate({mars_deg*-1} 170 170)"><circle cx="238" cy="170" r="3" fill="#e0603a"/></g>
```

The built-in **Segment**, **Binary** and **Solar** faces are complete examples; use **Make an editable copy** to take them apart.

**Keep it light:** blur and shadow effects are the slowest things to draw. Use them in faces that update once a minute, not in faces that show seconds.

## 6. Progress rings and bars

`{min_frac}` goes from 0 to 1 over each hour. `{sec_frac}`, `{hour_frac}` and `{day_frac}` work the same way over a minute, 12 hours, and a day.

**A bar that fills up over the hour:**
```svg
<rect x="20" y="100" width="{min_frac*260}" height="6" rx="3" fill="#7aa2ff"/>
```
`{min_frac*260}` multiplies the value, so the bar is 0 px wide at :00 and 260 px wide at :59.

**A ring:** a circle's outline length is `2 × 3.1416 × radius`. For radius 90 that's 565.5. Draw the visible part of the outline with `stroke-dasharray`, then rotate the ring −90° so it starts at the top:
```svg
<circle cx="110" cy="110" r="90" fill="none" stroke="#7aa2ff" stroke-width="8" stroke-linecap="round"
        stroke-dasharray="{min_frac*565.5} 999" transform="rotate(-90 110 110)"/>
```

---

## 7. Colour options (face.toml)

Every entry under `[vars]` becomes a setting people can change in **Settings → Appearance**, without touching your files:

```toml
[vars]
bg     = { type = "color",  default = "#1b2030", label = "Background" }
accent = { type = "color",  default = "#ff6a3d", label = "Accent" }
glow   = { type = "number", default = 4, min = 0, max = 12, label = "Glow" }
motto  = { type = "text",   default = "Carpe diem", label = "Motto" }
```

Use them in `face.svg` just like placeholders: `fill="{accent}"`, `stdDeviation="{glow}"`, `{motto}`.

---

## 7b. Make it smart: conditions, calculations and your own phrases

Faces can make decisions. For example, they can show a sun during the day and a moon at night, or say something different depending on the time.

**Show something only at certain times.** Wrap it in `{if …}` … `{end}`:

```svg
{if hour24 >= 7 and hour24 < 19}
  <circle cx="240" cy="50" r="20" fill="#ffd34d"/>     <!-- sun, from 7:00 to 18:59 -->
{else}
  <circle cx="240" cy="50" r="14" fill="#f1efe4"/>     <!-- moon the rest of the time -->
{end}
```

You can add as many in-between steps as you like with `{elif …}`, and you can put `{if}` blocks inside each other. `hour24` is the hour from 0 to 23. Other handy names are `minute`, `wday` (1 = Monday … 7 = Sunday), `day`, `MM` (month number) and `yyyy`.

**Calculate a value right in the drawing** with `{= …}`:

```svg
<rect width="300" height="200" fill="{= hour24 < 12 ? '#ffe9a8' : '#a8c8ff'}"/>
<circle cx="{= 20 + day_frac * 260}" cy="40" r="10" fill="#ffd34d"/>   <!-- moves across during the day -->
```

`condition ? this : that` means "if the condition is true, use *this*, otherwise *that*". Inside SVG attributes, put text in 'single quotes'.

**Your own phrases and values.** For anything bigger, add a `[computed]` section to `face.toml`. Each line works out a value that you can then use in `face.svg` as `{name}`:

```toml
[computed]
t    = "hour24 + minute / 60"        # 13.5 means 13:30
mood = "t < 7 ? 'Too early.' : t < 9 ? 'Coffee first.' : t < 12 ? 'Getting things done' : t < 13.5 ? 'Lunch!' : t < 17 ? 'Afternoon slump' : 'Off duty'"
tip  = "pick(doy, 'Drink some water', 'Stand up and stretch', 'Text a friend', 'Go outside')"
```

```svg
<text x="20" y="60" font-size="22">{mood}</text>
<text x="20" y="90" font-size="12">Today's tip: {tip}</text>
```

`pick(doy, …)` picks a different item every day of the year (`doy`). Use `pick(hour24, …)` for every hour, or `pick(minute, …)` for every minute.

**Countdowns and "days since".** `until(…)` gives the number of seconds until a moment, and `duration(…)` turns seconds into readable text:

```toml
[vars]
target = { type = "text", default = "12-25", label = "Count down to" }

[computed]
left = "until(target)"
```

```svg
<text x="20" y="60" font-size="30">{= duration(left)}</text>       <!-- 29d 6h 12m -->
<text x="20" y="90" font-size="14">{= floor(left / 86400)} sleeps to go</text>
```

`until` understands `"2026-12-25"` (a date), `"2026-12-25 18:30"` (a date and time), `"12-25"` (every year), `"17:00"` (every day) and `"fri 17:00"` (every week). `since("2019-06-01")` counts upwards instead, which is great for "days together" or "days without coffee". Because the target is a `[vars]` text option, people can change it in **Settings → Appearance** without touching the files.

**Blending colours.** `mix(colour1, colour2, amount)` blends two colours. Amount 0 gives the first colour, 1 the second, and 0.5 halfway. The built-in **Sky** face uses this to fade the sky from night to sunrise to day. Make an editable copy of **Sky** or **Countdown** to see complete examples.

**If you make a mistake** (a misspelled name, a forgotten `{end}`, `=` instead of `==`), the clock shows a red message saying what's wrong and on which line. The full list of names and functions is in `FACES.md`.

## 8. Fonts

- List fonts most people have, with fallbacks: `font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"`. Segoe UI is on Windows, Helvetica Neue on macOS, and Arial is almost everywhere.
- **Special font?** Put the `.ttf` or `.otf` file in your face's folder and use its family name, such as `font-family="Orbitron"`. Only share fonts whose licence allows it; Google Fonts are a safe bet.
- `font-weight="300"` is light, `400` normal, `600` semibold, and `700` bold, as long as the font includes those weights.

---

## 9. Designing in a drawing program

You can design in **Inkscape** (free), **Figma**, **Affinity Designer** or **Illustrator**, then export to SVG:

1. Make the artboard or page the size of your clock (for example 300 × 120 px) and design everything inside it.
2. Write the changing parts as real text objects with sample content such as `12:34` or `Saturday`. **Don't convert that text to outlines/paths**, or it can't change.
3. Export or save as **Plain SVG** (in Inkscape: *Save As → Plain SVG*; in Figma: *Export → SVG*, and untick *Outline text*).
4. Open the exported file in a text editor, find your sample text and replace it with placeholders: `12:34` becomes `{time}`, `Saturday` becomes `{weekday}`.
5. Optional: replace a colour such as `#1B2030` with `{bg}` and declare `bg` in `face.toml`, so people can recolour it in Settings.
6. Save it as `face.svg` in your face folder. Check that the top `<svg …>` tag has `width`, `height` and `viewBox`.

Drawing programs often add a lot of extra markup. That's fine, but if the file is huge, Inkscape's *Optimized SVG* option or the free website SVGOMG can slim it down.

---

## 10. When something goes wrong

| What you see | Likely cause | Fix |
|---|---|---|
| A red **"Watch face … has a problem"** badge | The SVG has a typing error, such as a missing `"` or `>` or an unclosed tag. | The badge names the problem and often the line number. |
| `{something}` appears literally on the clock | A misspelled placeholder, or a var you forgot to declare in `face.toml`. | Check the spelling in the tables above or in `FACES.md`. |
| The clock is invisible | Everything is transparent, outside the canvas, or the same colour as your wallpaper. | Add a background `rect` while testing. |
| Part of the face is cut off | Something extends outside `width`/`height`. | Enlarge the canvas (and the `viewBox`), or move things inwards. |
| An `&` breaks the face | `&` is special in SVG. | Write `&amp;` instead. |
| The face isn't listed in Settings | The file isn't named exactly `face.svg`, or it isn't inside its own folder. | Use `faces/your-face/face.svg`. |

**Checker (optional, for terminal fans):** `wristless --check-face your-face` lists problems, and `wristless --render-face your-face preview.png` saves a picture of it. On Windows, where the installer doesn't add Wristless to the PATH, use the full path:

```
"%LOCALAPPDATA%\Programs\Wristless\Wristless.exe" --check-face your-face
```

---

## 11. Sharing your face

Zip the face folder and send it. The recipient unzips it into their own faces folder and it shows up straight away. Faces can't contain scripts, so they're safe to share.

If your face uses conditions, `{= …}` or `[computed]`, add `requires = "0.2"` to its `face.toml`. Anyone on an older Wristless then sees a friendly "please update" message instead of a broken face.

Made something lovely? Share it with everyone by opening a pull request that adds your folder to `assets/faces/` at https://github.com/Urepthor/wristless.
