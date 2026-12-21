# Battery HUD

A small Windows app that shows the battery of your wireless mouse, keyboard and headset on the screen of your
SteelSeries keyboard.

<p>
  <img src="assets/screen-g502.jpg" width="49%" alt="Keyboard screen showing G502 X PLUS 84%">
  <img src="assets/screen-superlight.jpg" width="49%" alt="Keyboard screen showing PRO X 2 55%">
</p>

- If you have several mice, the screen follows the one you are using.
- Plugging in the charging cable of a Logitech mouse shows up right away.
- It works with or without SteelSeries GG running. G HUB is not needed either.
- It uses about 16 MB of memory.

With more than two devices, the screen shows two at a time and changes every five seconds. For example:

```
G502 X PLUS 82%+     five seconds later     L70 R80 C100
G915 TKL 60%
```

`+` means charging, which not every device tells. The second screen shows AirPods: left,
right and case. `--` means unknown, and devices that are not connected are left out.

**This is a beta**, and so far it has only been tested on one PC. If you try it with something else, please
[say whether it works](https://github.com/UvejsGj/battery-hud/issues).

## What works

Only the two Logitech mice in the first line have been tested on real ones. Everything marked "not tested"
follows what other projects found out about these devices.

| Mouse | Status |
|---|---|
| Logitech G502 X Plus and Pro X Superlight 2 (calls itself `PRO X 2`) | Works |
| Other Logitech mice with a USB receiver, also older ones | Should work, not tested |
| SteelSeries Aerox 3, 5 and 9, Prime, Prime Mini, Rival 3, Rival 650 and Rival Pro, all Wireless | Not tested |
| Razer wireless mice with a USB receiver | Not tested |
| Bluetooth mice of any brand | Not tested. Only if Windows shows their battery in its Bluetooth settings. |

| Keyboard or headset | Status |
|---|---|
| Logitech wireless keyboards | Not tested |
| Razer wireless keyboards | Not tested |
| Bluetooth keyboards and headsets of any brand | Not tested. Only if Windows shows their battery in its Bluetooth settings. |
| SteelSeries Arctis 1, 7, 7+, 7P, 7X and 9 Wireless, Arctis Nova 3P, 3X, 5, 7 and Pro Wireless, GameBuds | Not tested |
| AirPods | Not tested. Left and right may be swapped. |
| SteelSeries wireless keyboards | Not supported. How they report their battery is not publicly known. |

Other brands, such as Corsair, HyperX or Glorious, only work over Bluetooth, not with their USB receiver.

| Keyboard with a screen | With GG running | Without GG |
|---|---|---|
| Apex 5 | Works | Works |
| Apex Pro TKL (2023) with a cable | Should work, not tested | Works |
| Original Apex 7, Apex 7 TKL, Apex Pro and Apex Pro TKL | Should work, not tested | Should work, not tested |
| Other later versions of these | Should work, not tested | Not supported yet |

## What you need

- Windows 11, or Windows 10 version 2004 or later (only tested on Windows 11)
- A SteelSeries keyboard with a screen, see above
- At least one of the devices above
- For AirPods and other Bluetooth devices: Bluetooth switched on

## Install

1. Download the zip from the [Releases page](https://github.com/UvejsGj/battery-hud/releases) and extract it to a folder where it can stay.
2. Open `battery-hud.exe`. Windows may warn that it does not know the app, because the beta is not signed.
   **More info** then shows **Run anyway**.
3. Look for the green battery icon near the clock, possibly behind the `^` arrow.

Hover over the icon to see the levels, and whether the keyboard screen can be reached.

### Menu

Right-click the icon to open the menu. Every change counts right away.

| Item | What it does |
|---|---|
| **Refresh** | Reads all devices again |
| **Show** | Untick the devices you do not care about. They leave the screen and do not warn you. |
| **Switch devices every** | How long two devices stay on the screen before the next ones, if you have more than two |
| **Low battery warning** | When a battery gets this low, Windows notifies you once and the icon stays red until you charge it. For AirPods, the emptier one in use counts. |
| **Look for updates** | See below |
| **Start with Windows** | Starts the app when you sign in |

If **Do not disturb** is on in Windows, the notification only appears in the notification center. The icon turns red anyway.

### Updates

From beta 6 on, the app looks for a newer version when it starts and then once a day. If there is one, Windows shows
a notification and the menu gets the item **Update to** with the version. Click it, and the app downloads the new
version, puts it in the place of the old one and starts it. Your settings and **Start with Windows** stay as they are.
Nothing is installed without your click.

Beta 5 and older cannot do this. Choose **Exit** there, then install the new version as above and turn
**Start with Windows** on again if you use it.

### Remove

To remove the app, switch off **Start with Windows**, choose **Exit** and delete the folder.

## When it updates

Changes are shown as soon as a Logitech device or the AirPods report them. All other devices only answer when
they are asked, so they are read about every 30 seconds.

The app talks to your devices and to SteelSeries GG on the same PC, checks about once a second which mouse is being
used, and listens for the Bluetooth signals that AirPods send out. It never connects to the AirPods.

It only uses the internet to look for updates. For that it asks GitHub for the list of versions, and sends nothing about
you or your devices. As with every website you open, GitHub sees your IP address. **Look for updates** in the menu
switches this off, and then the app does not use the internet at all.

## Settings

The menu has the usual ones. For the others, edit `appsettings.json` beside the program, then start the app again:

| Setting | Default | Meaning |
|---|---|---|
| `PushIntervalSeconds` | 5 | How often the screen is sent even if nothing changed, and how often a missing mouse is looked for. Keep it under 60. |
| `PageSeconds` | 5 | **Switch devices every** in the menu. Any number of seconds works here. |
| `MousePollSeconds` | 30 | How often the devices are read even if they reported nothing |
| `PodsStaleSeconds` | 120 | Leave the AirPods out after this long without a signal |
| `CheckForUpdates` | true | **Look for updates** in the menu |
| `HiddenDevices` | [] | The names of the devices that are not ticked under **Show** in the menu |
| `LowBatteryPercent` | 20 | **Low battery warning** in the menu. Any number works here, and 0 means off. |
| `AirPods.MinRssi` | -65 | Ignore AirPods with a weaker signal than this (dBm) |
| `AirPods.ModelId` | null | Only accept this model (decimal), to ignore other people's AirPods |

## If something is wrong

Please [open an issue](https://github.com/UvejsGj/battery-hud/issues) with your mouse, your keyboard, the version at the top of the tray menu, and the output of
the matching tool in the `tools` folder, run from a terminal:

- `battery-probe.exe` prints the battery of every device it finds, except AirPods. `battery-probe.exe 60` reads
  60 times.
- `airpods-sniffer.exe` prints nearby AirPods signals, with the number to use for `AirPods.ModelId`.

Good to know:

- If you have several mice, the one you are using is shown. Two mice on receivers of the same model cannot be
  told apart.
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
SteelSeries GG was worked out by the [apex-tux](https://github.com/not-jan/apex-tux) project, and for the Apex Pro TKL
(2023) by [steelclock-go](https://github.com/pozitronik/steelclock-go).

How the other devices report their battery was worked out by [rivalcfg](https://github.com/flozz/rivalcfg)
(SteelSeries mice), [HeadsetControl](https://github.com/Sapd/HeadsetControl) (SteelSeries headsets),
[OpenRazer](https://github.com/openrazer/openrazer) (Razer), [Solaar](https://github.com/pwr-Solaar/Solaar)
(Logitech) and [BatteryHub](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor) (several of these). This
app uses what they found out, not their code.

MIT license, see [LICENSE.txt](LICENSE.txt). Included libraries are listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Battery HUD is an independent project. It is not made, endorsed or supported by SteelSeries, Logitech, Razer or Apple.
Their names are trademarks of their owners and are only used to say what the app works with.
