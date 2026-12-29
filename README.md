<p><img src="assets/readme/banner.png" alt="Battery HUD. The battery of your mouse, keyboard and headset, on the screen of your SteelSeries keyboard."></p>

<p align="center">
  <a href="https://github.com/UvejsGj/battery-hud/releases/latest"><img src="https://img.shields.io/github/v/release/UvejsGj/battery-hud" alt="Latest release"></a>
  <a href="https://github.com/UvejsGj/battery-hud/releases"><img src="https://img.shields.io/github/downloads/UvejsGj/battery-hud/total" alt="Downloads"></a>
  <a href="https://github.com/UvejsGj/battery-hud/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/UvejsGj/battery-hud/ci.yml?branch=main&amp;label=CI&amp;logo=github" alt="CI status"></a>
  <a href="#install"><img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4" alt="Platform: Windows 10 and 11"></a>
  <a href="LICENSE.txt"><img src="https://img.shields.io/badge/license-free%20to%20use-0B7A55" alt="License: free to use"></a>
</p>

So far it has only been tested on one PC. If you try it with something else, please
[say whether it works](https://github.com/UvejsGj/battery-hud/issues).

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/screen-dark.png">
  <img src="assets/readme/screen-light.png" alt="On your keyboard: two devices at once, each with its name, a battery bar and the percentage. A lightning bolt while charging. More than two devices take turns. A low battery stands out in a white box.">
</picture></p>

## Install

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/install-dark.png">
  <img src="assets/readme/install-light.png" alt="Three steps. 1: Get the installer, the file that ends with setup.exe. 2: Open it. Windows may not know it yet. Choose More info, then Run anyway. 3: Click the icon near the clock, or behind the ^ arrow.">
</picture></p>

Download the installer from the [latest release](https://github.com/UvejsGj/battery-hud/releases/latest). You need Windows 11, or
Windows 10 version 2004 or later (only tested on Windows 11).

Already have the app from a zip? Just run the installer. It closes the old copy and takes your settings along, and then
you can delete the old folder. If you don't want an installer, the zip is still there: extract it to a folder where it
can stay and open `battery-hud.exe`.

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/panel-dark.png">
  <img src="assets/readme/panel-light.png" alt="Click the icon near the clock. Your batteries: a panel shows what is on your keyboard right now, and every device with its battery. The eye hides a device from the keyboard, and it stops warning you. A page for each device: click one to see its last 7 days, and when you last charged it. How long they last: the app learns it from your own use, and the first number takes a few hours. Something missing? The app lists the devices it can see, and opens GitHub so you can tell me. Your settings: a button to check for updates, how often to switch devices, when to warn about a low battery, when to turn the keyboard screen off, what the icon near the clock shows, tell when a battery is full, show the battery of a PS4 controller over Bluetooth, start with Windows, and look for updates. Changes apply right away.">
</picture></p>

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/device-dark.png">
  <img src="assets/readme/device-light.png" alt="Click a device to see more. Its page shows how full it is, a chart of the last 7 days, the time left, how long a full charge lasts, and when you last charged it. The chart starts empty and fills up while the app runs. The icon near the clock shows your emptiest battery. In the settings you can choose how it looks: a battery, the exact percent as a number, or just the logo. All three turn red when a battery is low. With the switch Show in the tray icon you pick this device for the icon, instead of the emptiest one.">
</picture></p>

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/updates-dark.png">
  <img src="assets/readme/updates-light.png" alt="New version? One click. The app looks once a day, or when you click Check for updates. It tells you what's new and asks you first. Your settings stay as they are.">
</picture></p>

## What works

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/mice-dark.png">
  <img src="assets/readme/mice-light.png" alt="Mice. Works, tested on the real ones: Logitech G502 X Plus, and Logitech Pro X Superlight 2, which shows up as PRO X 2. Should work, not tested: other Logitech mice with a USB receiver, also older ones. Not tested: SteelSeries Aerox 3, 5 and 9, Prime and Prime Mini, Rival 3, 650 and Pro, all wireless. Razer wireless mice with a USB receiver. Bluetooth mice of any brand, only if Windows shows their battery in its Bluetooth settings.">
</picture></p>

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/others-dark.png">
  <img src="assets/readme/others-light.png" alt="Keyboards, headsets and controllers. Works, tested on the real one: PS4 controller on its cable or over Bluetooth, which shows up as DUALSHOCK 4. For Bluetooth, first turn it on in the settings. Coming soon: AirPods. The app can already read them, but this is not tested on real ones yet. Not tested: SteelSeries wireless headsets Arctis 1, 7, 7+, 7P, 7X and 9, Arctis Nova 3P, 3X, 5, 7 and Pro, and GameBuds. Logitech and Razer wireless keyboards. Bluetooth keyboards and headsets of any brand, only if Windows shows their battery in its Bluetooth settings. First PS4 controller, from 2013, and Sony's USB adapter for PS4 controllers. Not supported: SteelSeries wireless keyboards, because how they report their battery is not publicly known. Other brands, such as Corsair, HyperX or Glorious, only work over Bluetooth, not with their USB receiver.">
</picture></p>

<p><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/keyboards-dark.png">
  <img src="assets/readme/keyboards-light.png" alt="Keyboards with a screen. Apex 5: works with and without SteelSeries GG running. Apex Pro TKL (2023) with a cable: works with and without GG. The original Apex 7, 7 TKL, Pro and Pro TKL: should work with and without GG, not tested. Other later versions of these: should work with GG, not tested, and do not work without GG yet.">
</picture></p>

## More

<details>
<summary><b>Settings file</b></summary>

The panel has the usual settings. For the others, edit `appsettings.json`, then start the app again. It is in
`%LOCALAPPDATA%\Programs\Battery HUD`, or beside `battery-hud.exe` if you use the zip.

| Setting | Default | Meaning |
|---|---|---|
| `PushIntervalSeconds` | 5 | How often the screen is sent even if nothing changed, and how often a missing mouse is looked for. Keep it under 60. |
| `PageSeconds` | 5 | **Switch devices every** in the panel. Any number of seconds works here. |
| `MousePollSeconds` | 30 | How often the devices are read even if they reported nothing |
| `PodsStaleSeconds` | 120 | Leave the AirPods out after this long without a signal |
| `CheckForUpdates` | true | **Look for updates** in the panel |
| `HiddenDevices` | [] | The names of the devices with a crossed-out eye |
| `LowBatteryPercent` | 20 | **Low battery warning** in the panel. Any number works here, and 0 means off. |
| `NotifyWhenFull` | true | **Tell when a battery is full** in the panel |
| `ControllerBatteryOverBluetooth` | false | **PS4 battery over Bluetooth** in the panel |
| `ScreenOffMinutes` | 5 | **Turn the keyboard screen off** in the panel. Any number works here, and 0 means never. |
| `TrayIcon` | "Battery" | **Tray icon** in the panel: "Logo", "Battery" or "Number" |
| `TrayDevice` | null | The name of the device with **Show in the tray icon**. With null it's the emptiest battery. |
| `AirPods.MinRssi` | -65 | Ignore AirPods with a weaker signal than this (dBm) |
| `AirPods.ModelId` | null | Only accept this model (decimal), to ignore other people's AirPods |

</details>

<details>
<summary><b>How it knows the hours</b></summary>

The app watches how long each percent lasts while your PC is on, and works out the rest from that. So it needs a little
time first: about 4% of the battery, or two steps if the device only reports every 10%. With a mouse that lasts
40 hours that's an hour or two, and with one that lasts 130 hours about five.

- It's an estimate, and it means hours with the PC on. Time when the PC sleeps or is off does not count.
- If you change something, such as the lights of your mouse, the number follows over the next 10% or so.
- There are no hours while a device charges or is hidden, for devices that only report rough levels (such as 25%, 50%
  and 75%), and for two devices with the same name.

**Last charged** is the last time the app saw the device charge. If you charged it somewhere else, it's when the app
noticed that the battery is fuller.

What it has learned is in `battery-life.json`, beside `appsettings.json`: the names of your devices, how fast their
batteries drop, when you last charged them and how full they were over the last 7 days. It stays on your PC. To start
over, exit the app and delete the file.

</details>

<details>
<summary><b>How often it reads your devices, and what it sends</b></summary>

Changes are shown as soon as a Logitech device or the AirPods report them. All other devices only answer when
they are asked, so they are read about every 30 seconds.

The app talks to your devices and to SteelSeries GG on the same PC, checks about once a second which mouse is being
used, and listens for the Bluetooth signals that AirPods send out. It never connects to the AirPods. To turn the keyboard
screen off, it asks Windows how long ago you last used a mouse or keyboard, but not what you typed or clicked.

It only uses the internet to look for updates. For that it asks GitHub for the list of versions, and sends nothing about
you or your devices. As with every website you open, GitHub sees your IP address. If you turn off **Look for updates**,
the app only goes online when you click **Check for updates** or **Update**.

**Something missing?** first shows you a text with your battery levels and the models of your USB and Bluetooth devices,
without serial numbers or Bluetooth names. If you then choose **Open GitHub**, your browser opens a form with this text
in it, so GitHub gets it at that moment. Nobody else can read it until you submit the form.

The app also keeps a small problem log: when it started, why it closed, whether it found the keyboard screen, and errors.
It stays on your PC, never gets bigger than 64 KB, and your user name is left out.

</details>

<details>
<summary><b>If something is wrong</b></summary>

If a device or the keyboard screen is missing, click **Something missing?** in the panel. For everything else, please
[open an issue](https://github.com/UvejsGj/battery-hud/issues) with your mouse, your keyboard and the version (at the
bottom of the settings). If the app crashed or closed by itself, click **Problem log** in the settings and copy the last
lines into the issue.

If you want to look closer yourself, run one of the tools in the `tools` folder (beside `appsettings.json`, see above)
from a terminal:

- `battery-probe.exe` prints the battery of every device it finds, except AirPods. `battery-probe.exe 60` reads
  60 times.
- `airpods-sniffer.exe` prints nearby AirPods signals, with the number to use for `AirPods.ModelId`.

Good to know:

- If you have several mice, the one you are using is shown. Two mice on receivers of the same model cannot be
  told apart.
- AirPods support is coming soon. The app already listens for them, but that is not tested on real ones yet. They may not
  show up, and left and right may be swapped.
- Bluetooth devices, AirPods included, only show up while Bluetooth is on. Not every device tells when it is charging.
- A PS4 controller only knows its battery in steps of 10%, and the app shows the middle: 65% is anything from 60 to 69%.
  It guesses a little higher while it's on the cable, so it can also show another step after you plug it in again.
- Over Bluetooth, a PS4 controller does not tell its battery until a program such as Steam asks for it. If you turn on
  **PS4 battery over Bluetooth** in the settings, the app asks. Some old games cannot read the controller after that. For
  those, turn the setting off first, and then switch the controller off and on again. On a cable it makes no difference.
- `--` means that the battery is unknown.
- The keyboard screen turns off after 5 minutes without mouse or keyboard, and while the PC is locked, because dots that
  are always on wear out. A controller does not count as using the PC.
- While SteelSeries GG runs, the battery is shown through GG. When GG is closed or started, it can take up to about
  ten seconds until it is back on the screen. G HUB is not needed.
- If **Do not disturb** is on in Windows, notifications only go to the notification center. The icon turns red anyway
  when a battery is low, until you charge the device. For AirPods, the emptier one in use counts.
- The icon shows the logo while no battery level is known. A device that charges only counts when all of them do.
- Right-click the icon for a plain menu with the same settings.
- The app looks for a new version once a day. You don't have to wait for that: click **Check for updates** at the top of
  the settings, or **Check for updates now** in the menu. If there is one, you see what is new before you install it.
- The panel does not move if **Animation effects** are off in the Windows settings, under **Accessibility**.
- Opening the app again while it runs opens the panel.
- Beta 5 and older cannot update themselves. Run the installer instead, it keeps your settings.

</details>

<details>
<summary><b>Remove the app</b></summary>

Uninstall **Battery HUD** in the Windows settings, under **Apps**. That also deletes its settings,
the problem log and what it has learned about your batteries. If you installed beta 10 and then updated in the app, the
small file `battery-life.json` stays in `%LOCALAPPDATA%\Programs\Battery HUD`. You can delete that folder.

If you use the zip: turn off **Start with Windows** in the settings, choose **Exit** and delete the folder.

</details>

<details>
<summary><b>Build it yourself</b></summary>

Needs Rust with the Microsoft C++ build tools.

```
cargo run --release
cargo test
```

`release.ps1` builds the zip, and also the installer if you have [Inno Setup 7](https://jrsoftware.org/isinfo.php)
(`-Iscc` tells it where `ISCC.exe` is). If a build stops with `LNK1104`, the folder's path is too long for Microsoft's
linker: move the project, or set `CARGO_TARGET_DIR` to a short path.

</details>

<details>
<summary><b>Credits and license</b></summary>

The layout of the AirPods signal was worked out by the [OpenPods](https://github.com/adolfintel/OpenPods) and
[AirPodsDesktop](https://github.com/SpriteOvO/AirPodsDesktop) projects. How to draw on the keyboard without
SteelSeries GG was worked out by the [apex-tux](https://github.com/not-jan/apex-tux) project, and for the Apex Pro TKL
(2023) by [steelclock-go](https://github.com/pozitronik/steelclock-go).

How the other devices report their battery was worked out by [rivalcfg](https://github.com/flozz/rivalcfg)
(SteelSeries mice), [HeadsetControl](https://github.com/Sapd/HeadsetControl) (SteelSeries headsets),
[OpenRazer](https://github.com/openrazer/openrazer) (Razer), [Solaar](https://github.com/pwr-Solaar/Solaar)
(Logitech) and [BatteryHub](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor) (several of these). For the PS4
controller, it can be seen in Sony's own
[driver for Linux](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c). This app uses what they
found out, not their code.

The installer is made with [Inno Setup](https://jrsoftware.org/isinfo.php) by Jordan Russell and Martijn Laan.

Battery HUD is free to use. To share or sell copies of it, changed or not, you need my permission. The details are in
[LICENSE.txt](LICENSE.txt). Included libraries are listed in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Battery HUD is an independent project. It is not made, endorsed or supported by SteelSeries, Logitech, Razer, Apple or
Sony. Their names are trademarks of their owners and are only used to say what the app works with.

</details>
