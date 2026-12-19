# Battery HUD

Shows the battery of your Logitech mouse, and of your AirPods, on the screen of your SteelSeries keyboard.

<p>
  <img src="assets/screen-g502.jpg" width="49%" alt="Keyboard screen showing G502 X PLUS 84%">
  <img src="assets/screen-superlight.jpg" width="49%" alt="Keyboard screen showing PRO X 2 55%">
</p>

The screen follows the mouse you are using. With AirPods it looks like this:

```
G502 X PLUS 82%
L70 R80 C100
```

`+` after a number means charging, `--` means unknown. The second line appears once AirPods are found.

**This is a beta.** So far it has been tested on one PC, with a G502 X Plus, a Pro X Superlight 2 (which calls
itself `PRO X 2`) and a wired SteelSeries Apex 5.
AirPods support is experimental: it has not been tested with real AirPods yet, and left and right may be
swapped.

## What you need

- Windows 11, or Windows 10 version 2004 or later
- A SteelSeries keyboard with a screen, and SteelSeries GG running
- A wireless Logitech gaming mouse that reports its battery over HID++ 2.0, as recent Lightspeed mice do.
  G HUB is not needed.
- For AirPods: Bluetooth switched on

## Install

1. Download the zip from the [Releases page](https://github.com/UvejsGj/battery-hud/releases) and extract it to a folder where it can stay.
2. Open `battery-hud.exe`. Windows may warn that it does not know the app, because the beta is not signed.
   **More info** then shows **Run anyway**.
3. Look for the green battery icon near the clock, possibly behind the `^` arrow.

Right-click the icon for **Refresh**, **Start with Windows** and **Exit**. Hover over it to see the levels, and
whether SteelSeries GG is answering.

To remove the app, switch off **Start with Windows**, choose **Exit** and delete the folder.

## When it updates

Changes are shown as the mouse, Windows or the AirPods report them. Timers cover anything that was not
reported.

The app does not use the internet. It only talks to the mouse and to SteelSeries GG on the same PC, checks about
once a second which mouse is being used, and listens for the Bluetooth signals that AirPods send out. It never connects to the AirPods.

## Settings

Edit `appsettings.json` beside the program, then start the app again:

| Setting | Default | Meaning |
|---|---|---|
| `PushIntervalSeconds` | 5 | How often the screen is sent even if nothing changed, and how often a missing mouse is looked for. Keep it under 60. |
| `MousePollSeconds` | 30 | How often the mouse is read even if it reported nothing |
| `PodsStaleSeconds` | 120 | Show `PODS --` after this long without an AirPods signal |
| `AirPods.MinRssi` | -65 | Ignore AirPods with a weaker signal than this (dBm) |
| `AirPods.ModelId` | null | Only accept this model (decimal), to ignore other people's AirPods |

## If something is wrong

Please [open an issue](https://github.com/UvejsGj/battery-hud/issues) with your mouse, your keyboard, the version at the top of the tray menu, and the output of
the matching tool in the `tools` folder, run from a terminal:

- `mouse-probe.exe` prints the battery of every Logitech mouse it finds. `mouse-probe.exe 60` reads 60 times.
- `airpods-sniffer.exe` prints nearby AirPods signals, with the number to use for `AirPods.ModelId`.

Good to know:

- If you have several Logitech mice, the one you are using is shown. Two mice on receivers of the same model
  cannot be told apart.
- Long mouse names are shortened to 11 characters so that the percentage always fits.

## Build it yourself

Needs Rust with the Microsoft C++ build tools.

```
cargo run --release
cargo test
```

`release.ps1` builds the zip. If a build stops with `LNK1104`, the folder's path is too long for Microsoft's
linker: move the project, or set `CARGO_TARGET_DIR` to a short path.

## Credits and license

The layout of the AirPods signal was worked out by the [OpenPods](https://github.com/adolfintel/OpenPods) and
[AirPodsDesktop](https://github.com/SpriteOvO/AirPodsDesktop) projects.

MIT license, see [LICENSE.txt](LICENSE.txt). Included libraries are listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Battery HUD is an independent project. It is not made, endorsed or supported by SteelSeries, Logitech or Apple.
Their names are trademarks of their owners and are only used to say what the app works with.
