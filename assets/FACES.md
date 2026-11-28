# Wristless watch face format

A watch face is a **folder** inside the Wristless faces folder, containing two text files:

```
faces/
  my-face/          <- folder name = the face's id (lowercase, no spaces)
    face.toml       <- name and user-adjustable options
    face.svg        <- the design: plain SVG with {placeholders}
    MyFont.ttf      <- optional: fonts placed here can be used by name
```

Wristless redraws the face only when a placeholder value changes. Faces that use seconds or analog hands (which move a little every second) redraw once per second; a digital face without seconds redraws once per minute.

Making a face by hand rather than with AI? HOW-TO-MAKE-FACES.md, in the same folder, is a friendly step-by-step guide.

## face.toml

```toml
name = "Sunset"                         # shown in menus
author = "Your name"
description = "Retro 80s sunset clock"

[vars]                                  # options the user can change in Settings
bg     = { type = "color", default = "#1a1033", label = "Background" }
fg     = { type = "color", default = "#ff4fd8", label = "Time" }
accent = { type = "color", default = "#ffb347", label = "Sun" }
glow   = { type = "number", default = 6, min = 0, max = 20, label = "Glow" }
```

Var types are `color` (use `#rrggbb`), `number` (with `min`/`max`) and `text`. Use each var in the SVG as `{bg}`, `{glow}`, etc.

## face.svg

A normal SVG file. It **must** have `width`, `height` and `viewBox`: they set the clock's size in pixels at 100% (keep it between 150 and 500 px wide). Anything outside the canvas is cut off, and transparent areas show the desktop behind the clock.

Write `{name}` anywhere in the file (inside text, or in attribute values) and Wristless replaces it with the current value.

| Placeholder | Example | Meaning |
|---|---|---|
| `{time}` | `16:05` / `4:05:09 PM` | time formatted per the user's settings (12/24h, seconds) |
| `{date}` | `Sat 28 Nov 2026` | date formatted per the user's settings |
| `{hour}` | `16` / `4` | hour per the user's 12/24h setting |
| `{HH}` `{H}` | `07` `7` | hour, 24h, padded / unpadded |
| `{hh}` `{h}` | `07` `7` | hour, 12h, padded / unpadded |
| `{mm}` `{ss}` | `05` `09` | minutes, seconds (padded) |
| `{ampm}` | `PM` | AM/PM in 12h mode, empty in 24h mode |
| `{AMPM}` | `PM` | always AM or PM |
| `{H1}{H2}` `{M1}{M2}` `{S1}{S2}` | `0` `7` | single digits (H1/H2 follow the 12/24h setting) |
| `{weekday}` `{wd}` | `Saturday` `Sat` | day name |
| `{day}` `{dd}` | `8` `08` | day of month |
| `{month}` `{mon}` `{MM}` | `November` `Nov` `11` | month |
| `{yyyy}` `{yy}` | `2026` `26` | year |
| `{week}` `{doy}` | `48` `332` | ISO week, day of year |
| `{tz}` `{label}` | `CET` `Tokyo` | time zone abbreviation, the clock's label |
| `{hour_deg}` `{min_deg}` `{sec_deg}` | `122.5` | analog hand angles in degrees (0 = 12 o'clock); hour and minute creep forward every second |
| `{hour_deg_m}` `{min_deg_m}` | `122.5` `30` | hand angles that move only once a minute: use these in faces **without** a second hand, so they redraw once a minute instead of every second |
| `{hour_frac}` `{min_frac}` `{sec_frac}` `{day_frac}` | `0.34` | progress 0 to 1 over 12h / hour / minute / day |
| `{week_frac}` `{month_frac}` `{year_frac}` | `0.77` | progress 0 to 1 over the week (Mon–Sun) / month / year |
| `{day_pct}` `{week_pct}` `{month_pct}` `{year_pct}` | `42` | the same as whole percentages |
| `{words_rel}` `{words_hour}` | `twenty past` `four` | fuzzy time in words (`words_rel` is empty on the hour, then `words_hour` is `four o'clock`) |
| `{weekend_in}` | `in 2d 6h 12m` | countdown to Saturday 00:00, or `is here!` on Saturday and Sunday |
| `{vibe}` | `Coffee o'clock` | a playful phrase for the hour of the day |
| `{mercury_deg}` `{venus_deg}` `{earth_deg}` `{mars_deg}` `{jupiter_deg}` `{saturn_deg}` `{uranus_deg}` `{neptune_deg}` | `66.4` | each planet's real position around the Sun, in degrees counter-clockwise as seen from above (0 = towards the March equinox). Draw a planet on the +x axis and use `rotate({mars_deg*-1} cx cy)`. |
| `{moon_deg}` | `187.2` | the Moon's position around Earth (same convention) |
| `{moon_phase}` `{moon_illum}` `{moon_age}` | `Waxing gibbous` `0.83` `0.38` | phase name, lit fraction (0–1), and progress through the lunar month (0 new, 0.5 full) |
| `{blink}` | `1` / `0` | alternates every second (e.g. `fill-opacity="{blink}"`) |
| `{bg_opacity}` | `0.8` | the background opacity the user chose (0 to 1) |

Modifiers:
- `{wd|upper}` gives SAT, and `{month|lower}` gives november.
- `{H1|seg_a}` … `{H1|seg_g}` give `1` if that segment of a **7-segment display** is lit for the digit, else `0`. Segments: a top, b top right, c bottom right, d bottom, e bottom left, f top left, g middle. Use with `fill-opacity`.
- `{S2|bit0}` … `{S2|bit3}` give bit 0 (worth 1), bit 1 (2), bit 2 (4) or bit 3 (8) of a number, for **binary clocks**.
- `{min_frac*360}` multiplies a number, after any modifier. This is useful for progress rings: `stroke-dasharray="{min_frac*603.2} 999"`, where 603.2 is the circle's circumference (2πr). It also works with negative numbers: `{mars_deg*-1}`.

## Rules and tips

1. **Prefer `{time}` and `{date}`** for text clocks, so the user's 12/24h, seconds and date-format settings apply. Leave room for the longest value: `12:34:56 PM`.
2. **Analog hands:** draw each hand pointing straight up (to 12 o'clock) and rotate it around the dial's center:
   `<g transform="rotate({min_deg} 110 110)"> ... </g>`
3. **Use `{bg_opacity}`** for the main background (`fill-opacity="{bg_opacity}"`) so the user's Background slider works.
4. **Fonts:** list fallbacks, e.g. `font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"`. To use a special font, put its `.ttf`/`.otf` file in the face folder and refer to it by its family name.
5. **Supported:** shapes, paths, text, `tspan`, gradients, patterns, clip paths, masks, filters (blur, drop shadow), `<use>`, and images (local files in the face folder, or `data:` URIs).
   **Not supported:** JavaScript, CSS animations, `<foreignObject>`, web fonts and remote URLs. Wristless animates the face by redrawing it, so don't add animation.
6. Keep it small and simple: a few KB of SVG is plenty.
7. **Keep it light.** Filters (blur, drop shadows, turbulence) are by far the most expensive thing to draw. They're fine in faces that redraw once a minute, but avoid them in faces that show seconds, `{sec_deg}` or `{blink}`. For a glow, a wide semi-transparent stroke behind the shape is much cheaper than a blur.

## Complete example

`face.toml`:
```toml
name = "Pill"
author = "Wristless"

[vars]
bg = { type = "color", default = "#11141c", label = "Background" }
fg = { type = "color", default = "#f2f4f8", label = "Text" }
accent = { type = "color", default = "#5fd39a", label = "Accent" }
```

`face.svg`:
```svg
<svg xmlns="http://www.w3.org/2000/svg" width="290" height="48" viewBox="0 0 290 48">
  <rect x="1" y="1" width="288" height="46" rx="23" fill="{bg}" fill-opacity="{bg_opacity}"
        stroke="#ffffff" stroke-opacity="0.12"/>
  <circle cx="25" cy="24" r="5" fill="{accent}"/>
  <text x="41" y="31.5" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="21" font-weight="600" fill="{fg}">{time}</text>
  <text x="272" y="30" text-anchor="end" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif"
        font-size="13.5" fill="{fg}" fill-opacity="0.65">{wd} {day} {mon}</text>
</svg>
```

## Checking your face

- Save the folder in the faces folder (right-click a clock and choose **Open faces folder…**). It shows up in **Watch face** right away, and if something is wrong the clock shows a red message explaining what.
- Command line: `wristless --check-face my-face` lists problems, and `wristless --render-face my-face preview.png --time 10:09:30` saves a picture. AI coding agents can use these to check their own work.
- More examples: the built-in faces at https://github.com/Urepthor/wristless/tree/main/assets/faces
