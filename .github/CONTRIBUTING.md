# Helping with Battery HUD

Thanks for having a look! You don't have to write code to help.

## Tell me what works

This helps the most, because I only have a few devices myself. If you use the app with another keyboard, mouse, headset or
controller, please [say whether it works](https://github.com/UvejsGj/battery-hud/issues/new/choose). "It works" is just
as useful as "it does not".

## Something is wrong, or you have an idea

[Open an issue](https://github.com/UvejsGj/battery-hud/issues/new/choose) and pick what fits. If you found a security
problem, please use the [private form](https://github.com/UvejsGj/battery-hud/security/advisories/new) instead.

## Change the code

For something bigger, open an issue first, so that you don't do work for nothing.

You need Windows and Rust with the Microsoft C++ build tools. You don't need a keyboard with a screen for most things.

```
cargo run --release
cargo test
```

Exit the installed app first (right-click its icon), because only one copy can run at a time.

- Where to find things: `src/panel.rs` says what is in the panel, `src/devices.rs` finds the mice, `src/others.rs` reads
  all other devices, and `src/keyboard.rs` draws on the keyboard screen. The tests are in `tests/suite`.
- Please add a test for what you change. The tests run without any devices. GitHub also runs them on every pull request.
- One change per pull request makes it easier for me to look at.
- **Be careful with what you send to devices.** Some commands change a device for good. Only send what is documented, or
  what another project already uses on the same model, and say in the pull request where you found it.

You can read, build and change the code for yourself. To share or sell copies you need my permission, see the
[license](../LICENSE.txt). If you send me a change, you allow me to use it in Battery HUD, also if I change the license
later.
