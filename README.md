<img src="assets/hudclock.svg" width="80" height="80" alt="">

# HudClock

HudClock is a floating desktop clock for Windows, built with Rust and GPUI. Choose an analog or digital face, pin it above your windows, and turn on click-through to keep working underneath it.

<a id="contents"></a>

## **📑 INDEX**

* [**📋 Requirements**](#requirements)
* [**📦 Installation**](#installation)
  * [Run the executable](#run-the-executable)
  * [Build from source](#build-from-source)
* [**🚀 Quick Start**](#quick-start)
  * [Position the clock](#position-clock)
  * [Choose a face and time format](#choose-a-face)
  * [Set up a transparent overlay](#transparent-overlay)
* [**🕒 Clock faces and time formats**](#clock-faces-and-time-formats)
  * [Analog](#analog)
  * [Digital](#digital)
  * [Metric time](#metric-time)
* [**🖱️ Controls and shortcuts**](#controls-and-shortcuts)
  * [Toolbar](#toolbar)
  * [Keyboard shortcuts](#keyboard-shortcuts)
  * [Click-through and system tray](#click-through-and-system-tray)
* [**⚙️ Settings reference**](#settings-reference)
  * [Transparency](#transparency)
  * [Saved preferences](#saved-preferences)
  * [Start with Windows](#start-with-windows)
* [**🛠️ Troubleshooting**](#troubleshooting)
* [**💻 Development**](#development)
  * [Project structure](#project-structure)
* [**❤️ Credits**](#credits)
* [**📄 License**](#license)

## Requirements

| What you want to do | What you need |
|---|---|
| Run `hudclock.exe` | A Windows desktop |
| Build from source | [Rust and Cargo](https://rustup.rs/) with the Windows MSVC toolchain, Visual Studio Build Tools with **Desktop development with C++**, and the Windows SDK |

## Installation

### Run the executable

If you already have `hudclock.exe`, place it in a folder you plan to keep and double-click it. HudClock uses your computer’s local time. You can [customize the clock](#quick-start) immediately.

### Build from source

Open PowerShell in the directory containing [Cargo.toml](Cargo.toml) and run the following commands.

```powershell
cargo build --release --locked
.\target\release\hudclock.exe
```

Cargo places the optimized executable in `target\release\`. Close HudClock before building a replacement at the same path.

## Quick Start

<a id="position-clock"></a>

### 1. Position the clock

Drag the left side of the title bar to move the clock. Drag the dotted grip in the lower-right corner to resize it. **Always on top** is enabled by default. You can turn it off in **Settings → Behavior**.

<a id="choose-a-face"></a>

### 2. Choose a face and time format

Right-click the clock face or press `Ctrl+,` while the clock has focus. In the **Time** tab, choose **Analog** or **Digital**, then select **12-hour**, **24-hour**, or **Metric**. Changes appear immediately.

For a compact clock, drag the lower-right grip inward, then click **Hide toolbar** to the right of the pointer icon. The window fits the clock and date with [adjustable padding](#transparency). Drag anywhere on the clock to move it. Double-click to restore the toolbar and your previous window size. Turn off **Show date** in **Digital** for just the time.

<a id="transparent-overlay"></a>

### 3. Set up a transparent overlay

1. In **Transparency**, set **Dark backdrop** to **0%** and leave **Clock elements** at **100%**.
2. In **Behavior**, keep **Show tray icon in click-through** enabled.
3. Click the pointer icon on the toolbar to hide the controls and pass clicks through to the window underneath.

**To bring the controls back**, press `Ctrl+Shift+C` or left-click the HudClock tray icon.

[↑ Back to index](#contents)

## Clock faces and time formats

### Analog

Choose **Hands**, **Circles**, or **Hands + circles** in the **Analog** tab. With circles enabled, turn on **Numbers in circles** to show each hand’s value.

| Shape | How the indicators move |
|---|---|
| **Circle** | Hands rotate around a round dial. |
| **Projected rectangle** | Each hand points in its usual direction and extends to the rectangular edge. |
| **Rectangle path** | Indicators travel equal distances along the perimeter in equal amounts of time. |

On the **24-hour dial**, noon is at the top and midnight is at the bottom. The hour hand completes one turn per day.

Enable **Smooth movement** to set the update rate from 1 to 120 updates per second. Scroll down for font settings and independent stroke, fill, and text colors for the hour, minute, and second indicators.

### Digital

Choose **Modern** for text with an adjustable font family, size, and weight. Choose **Seven-segment** for a digital display with individually drawn segments and adjustable digit size.

In 12-hour mode, the clock shows **AM** or **PM**. Turning off **Show minutes** also hides digital seconds. The day and date scale with the digits. Narrow windows use abbreviated month names.

### Metric time

Metric time divides the day into **10 hours**, each with **100 minutes** of **100 seconds**. One metric second lasts 0.864 standard seconds.

| Local time | Metric time |
|---|---|
| Midnight | `0:00:00` |
| 6 AM | `2:50:00` |
| Noon | `5:00:00` |
| 6 PM | `7:50:00` |

Select **Time → Metric** and enable **Show standard time below metric time** to see both readings together.

[↑ Back to index](#contents)

## Controls and shortcuts

### Toolbar

Hover over a button to see its action. The toolbar shows more controls as you widen the window.

| Control | Action |
|---|---|
| `12h` / `24h` / `10h` | Cycle through 12-hour, 24-hour, and metric time. |
| Clock or digital display icon | Switch to the face shown on the button. |
| Sliders icon | Open settings. |
| Pointer icon | Enable click-through. |
| Up arrow under a line | Hide the toolbar. Drag the clock to move it or double-click to bring the toolbar back. |
| `m` / `s` / calendar | Toggle minutes, seconds, or the date. |
| `╱` / `●` / `#` | Toggle analog hands, circles, or numbers inside circles. |
| Opacity and scale sliders | Adjust window opacity, backdrop, clock elements, and scale. |
| Window buttons | Minimize the clock, toggle its maximized state, or quit HudClock. |

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+Shift+C` | Toggle click-through globally when available. If minimized, restore the clock. |
| `Ctrl+,` | Open settings while the clock has focus. |
| `Tab` / `Shift+Tab` | Move between controls. |
| Arrow keys | Adjust a focused slider by one step. |
| `Home` / `End` | Move a focused slider to its minimum or maximum. |
| `Page Up` / `Page Down` | Scroll through the current settings tab. |
| `Esc` | Leave the font or color picker, or close settings. |

### Click-through and system tray

Click-through fits the window to the clock and passes clicks to the app underneath. The mint bar below the unlock reminder counts down four seconds. When it runs out, the window shrinks to the clock alone. Turn off the reminder in **Settings → Behavior** to skip it.

HudClock remembers both compact modes across restarts. Unlocking restores the previous window size and position.

* **Left-click** the tray icon to restore the clock and turn off click-through.
* **Right-click** the tray icon for **Show clock**, **Settings**, **Click-through**, and **Quit HudClock**.

If another app has claimed `Ctrl+Shift+C`, keep the tray icon enabled in click-through mode. HudClock checks that you have a way to regain control before enabling it.

[↑ Back to index](#contents)

## Settings reference

| Tab | What you can change or view |
|---|---|
| **Time** | Clock face, time format, minutes, seconds, date, and the standard time below metric time |
| **Analog** | Style, shape, hands, smooth movement, update rate, scale, typography, and colors |
| **Digital** | Modern or seven-segment digits, typography, and visible time components |
| **Behavior** | Always on top, click-through, reminders, taskbar and tray visibility, and startup |
| **Transparency** | Window opacity, backdrop, clock elements, padding, and rainbow border |
| **Settings** | Save status and a shortcut to the settings folder |
| **About** | App version and license |

### Transparency

| Slider | Range | Default | Controls |
|---|---|---|---|
| Window opacity | 5–100% | 100% | The clock area as a whole |
| Dark backdrop | 0–100% | 98% | The background behind the clock |
| Clock elements | 0–100% | 100% | Hands, indicators, digits, and date |
| Horizontal padding | 0–24 px | 6 px | Space on the left and right of the clock |
| Vertical padding | 0–24 px | 4 px | Space above and below the clock |
| Border thickness | 1–6 px | 2 px | Width of the rainbow outline |
| Rotation speed | 0–4× | 1× | At 1× the colors make one clockwise turn every eight seconds |

Padding and the rainbow border apply when the toolbar is hidden or [click-through](#click-through-and-system-tray) is on. The window resizes as you adjust the spacing. Turn on **Rainbow border** to reveal the thickness and speed sliders. Set the speed to **0×** to pause the colors. They also stay still when Windows animation effects are off.

### Saved preferences

HudClock saves changes automatically to `%APPDATA%\HudClock\hudclock-rs.json`. Open the **Settings** tab and select **Open settings folder** to find the file.

**Reset defaults** restores the clock’s appearance and behavior while keeping its position, size, maximized state, and Windows startup preference.

### Start with Windows

In **Behavior → Startup**, turn on **Start HudClock when I sign in**. Windows uses the path of the running executable. If you move it later, launch it from its new location and switch this option off and back on.

## Troubleshooting

| Problem | What to try |
|---|---|
| The clock ignores clicks. | Click the tray icon or press `Ctrl+Shift+C` to leave click-through mode. |
| A toolbar button is missing. | Widen the window or right-click the clock face to open settings. |
| The clock face is invisible. | In **Transparency**, raise **Window opacity** and **Clock elements**. |
| Digital seconds are missing. | In **Time**, enable both **Show minutes** and **Show seconds**. |
| HudClock reports **Settings unreadable · Saving paused**. | Close HudClock, back up the [preferences file](#saved-preferences), and correct the JSON or rename the file. Restart to load the corrected settings or start with defaults. |
| The build cannot find `link.exe` or `rc.exe`. | Check that the C++ build tools and Windows SDK are installed, then reopen PowerShell. |

[↑ Back to index](#contents)

## Development

Run the app locally and check your changes from the project root.

```powershell
cargo run --locked
```

```powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

### Project structure

| Path | Purpose |
|---|---|
| [`src/main.rs`](src/main.rs) | Application startup and window creation |
| [`src/clock.rs`](src/clock.rs) | Time conversion, hand positions, and tick timing |
| [`src/desktop.rs`](src/desktop.rs) | Windows integration, global shortcut, tray menu, and click-through |
| [`src/desktop/overlay.rs`](src/desktop/overlay.rs) | Window fitting and restoration |
| [`src/model.rs`](src/model.rs) | Shared state, live updates, and automatic saving |
| [`src/settings.rs`](src/settings.rs) | Defaults, JSON validation, window placement, and startup settings |
| [`src/ui/`](src/ui/) | Clock faces, toolbar, settings window, and pickers |
| [`assets/`](assets/) | Application icon and toolbar artwork |

## Credits

* Inspired by the original [HudClock](https://github.com/lionfire/hudclock) by LionFire.
* [GPUI](https://gpui.rs/) renders the desktop interface.
* [Chrono](https://github.com/chronotope/chrono) supplies local time and date formatting.
* [Serde](https://serde.rs/) handles the saved preferences with `serde_json`.

## License

HudClock’s source code and original artwork, including the [app icon](assets/hudclock.svg), are covered by the [MIT License](LICENSE).

[↑ Back to index](#contents)
