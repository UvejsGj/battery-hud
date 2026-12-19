# Battery HUD

Shows the battery of your Logitech mouse and other wireless devices on the screen of your SteelSeries keyboard.

<p>
  <img src="assets/screen-g502.jpg" width="49%" alt="Keyboard screen showing G502 X PLUS 84%">
  <img src="assets/screen-superlight.jpg" width="49%" alt="Keyboard screen showing PRO X 2 55%">
</p>

The screen follows the mouse you are using. With more devices it shows two at a time and changes every five
seconds, then starts over. With AirPods it looks like this:

```
G502 X PLUS 82%
L70 R80 C100
```

`+` after a number means charging, `--` means unknown. Devices that are not connected are left out.

**This is a beta.** So far it has been tested on one PC, with a G502 X Plus, a Pro X Superlight 2 (which calls
itself `PRO X 2`) and a wired SteelSeries Apex 5.
These are experimental, because they have not been tested with real devices yet:

- AirPods. Left and right may be swapped.
- Logitech wireless keyboards.
- Bluetooth headsets that tell Windows their battery level. Windows shows it in its Bluetooth settings.

## What you need

- Windows 11, or Windows 10 version 2004 or later
- A SteelSeries keyboard with a screen. With SteelSeries GG running, every model that GG can show text on should
  work. Without GG, the app draws on the screen itself. That works on the Apex 5, and should work on the original
  Apex 7, Apex 7 TKL, Apex Pro and Apex Pro TKL, which have not been tested. Later versions of them need GG.
- A wireless Logitech gaming mouse that reports its battery over HID++ 2.0, as recent Lightspeed mice do.
  G HUB is not needed.
- For AirPods and other Bluetooth headsets: Bluetooth switched on

## Install

1. Download the zip from the [Releases page](https://github.com/UvejsGj/battery-hud/releases) and extract it to a folder where it can stay.
2. Open `battery-hud.exe`. Windows may warn that it does not know the app, because the beta is not signed.
   **More info** then shows **Run anyway**.
3. Look for the green battery icon near the clock, possibly behind the `^` arrow.

Right-click the icon for **Refresh**, **Start with Windows** and **Exit**. Hover over it to see the levels, and
whether the keyboard screen can be reached.

To remove the app, switch off **Start with Windows**, choose **Exit** and delete the folder.

## When it updates

Changes are shown as the mouse, Windows or the AirPods report them. Timers cover anything that was not
reported.

The app does not use the internet. It only talks to your devices and to SteelSeries GG on the same PC, checks about
once a second which mouse is being used, and listens for the Bluetooth signals that AirPods send out. It never connects to the AirPods.

## Settings

Edit `appsettings.json` beside the program, then start the app again:

| Setting | Default | Meaning |
|---|---|---|
| `PushIntervalSeconds` | 5 | How often the screen is sent even if nothing changed, and how often a missing mouse is looked for. Keep it under 60. |
| `PageSeconds` | 5 | How long two devices stay on the screen before the next ones |
| `MousePollSeconds` | 30 | How often the devices are read even if they reported nothing |
| `PodsStaleSeconds` | 120 | Leave the AirPods out after this long without a signal |
| `AirPods.MinRssi` | -65 | Ignore AirPods with a weaker signal than this (dBm) |
| `AirPods.ModelId` | null | Only accept this model (decimal), to ignore other people's AirPods |

## If something is wrong

Please [open an issue](https://github.com/UvejsGj/battery-hud/issues) with your mouse, your keyboard, the version at the top of the tray menu, and the output of
the matching tool in the `tools` folder, run from a terminal:

- `battery-probe.exe` prints the battery of every Logitech mouse and keyboard and Bluetooth headset it finds.
  `battery-probe.exe 60` reads 60 times.
- `airpods-sniffer.exe` prints nearby AirPods signals, with the number to use for `AirPods.ModelId`.

Good to know:

- If you have several Logitech mice, the one you are using is shown. Two mice on receivers of the same model
  cannot be told apart.
- The app leaves the screen to SteelSeries GG while GG runs. When GG is closed or started, it can take up to about
  ten seconds until the right one draws.
- Long names are shortened to 11 characters so that the percentage always fits.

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
[AirPodsDesktop](https://github.com/SpriteOvO/AirPodsDesktop) projects. How to draw on the keyboard without
SteelSeries GG was worked out by the [apex-tux](https://github.com/not-jan/apex-tux) project.

MIT license, see [LICENSE.txt](LICENSE.txt). Included libraries are listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Battery HUD is an independent project. It is not made, endorsed or supported by SteelSeries, Logitech or Apple.
Their names are trademarks of their owners and are only used to say what the app works with.
