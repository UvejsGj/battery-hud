# Battery HUD

A small Windows app that shows the battery of your Logitech mouse and other wireless devices on the screen of
your SteelSeries keyboard.

<p>
  <img src="assets/screen-g502.jpg" width="49%" alt="Keyboard screen showing G502 X PLUS 84%">
  <img src="assets/screen-superlight.jpg" width="49%" alt="Keyboard screen showing PRO X 2 55%">
</p>

- If you have several mice, the screen follows the one you are using.
- Plugging in the mouse's charging cable shows up right away.
- It works with or without SteelSeries GG running. G HUB is not needed either.
- It uses about 16 MB of memory.

With more than two devices, the screen shows two at a time and changes every five seconds. For example:

```
G502 X PLUS 82%+     five seconds later     L70 R80 C100
G915 TKL 60%
```

`+` means charging, which Windows does not tell for Bluetooth headsets. The second screen shows AirPods: left,
right and case. `--` means unknown, and devices that are not connected are left out.

**This is a beta**, and so far it has only been tested on one PC. If you try it with something else, please
[say whether it works](https://github.com/UvejsGj/battery-hud/issues).

## What works

| Device | Status |
|---|---|
| Logitech wireless mice | Works. Tested with a G502 X Plus and a Pro X Superlight 2, which calls itself `PRO X 2`. |
| Logitech wireless keyboards | Experimental, not tested on a real one yet |
| Bluetooth headsets | Experimental, not tested on a real one yet. Only if Windows shows their battery in its Bluetooth settings. |
| AirPods | Experimental, not tested on real ones yet. Left and right may be swapped. |
| SteelSeries wireless devices | Not supported yet |

| Keyboard with a screen | With GG running | Without GG |
|---|---|---|
| Apex 5 | Works | Works |
| Original Apex 7, Apex 7 TKL, Apex Pro and Apex Pro TKL | Should work, not tested | Should work, not tested |
| Later versions of these | Should work, not tested | Not supported yet |

## What you need

- Windows 11, or Windows 10 version 2004 or later (only tested on Windows 11)
- A SteelSeries keyboard with a screen, see above
- At least one of the devices above. Logitech devices have to report their battery over HID++ 2.0, as recent
  Lightspeed mice do.
- For AirPods and other Bluetooth headsets: Bluetooth switched on

## Install

1. Download the zip from the [Releases page](https://github.com/UvejsGj/battery-hud/releases) and extract it to a folder where it can stay.
2. Open `battery-hud.exe`. Windows may warn that it does not know the app, because the beta is not signed.
   **More info** then shows **Run anyway**.
3. Look for the green battery icon near the clock, possibly behind the `^` arrow.

To update, choose **Exit** in the old version first. If **Start with Windows** was on, turn it on again in the
new one.

Right-click the icon for **Refresh**, **Start with Windows** and **Exit**. Hover over it to see the levels, and
whether the keyboard screen can be reached.

To remove the app, switch off **Start with Windows**, choose **Exit** and delete the folder.

## When it updates

Changes are shown as soon as the mouse, Windows or the AirPods report them. The mouse, keyboard
and headsets are also read again about every 30 seconds, in case something was not reported.

The app does not use the internet. It only talks to your devices and to SteelSeries GG on the same PC, checks
about once a second which mouse is being used, and listens for the Bluetooth signals that AirPods send out. It
never connects to the AirPods.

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
  ten seconds until the battery is back on the screen.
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
