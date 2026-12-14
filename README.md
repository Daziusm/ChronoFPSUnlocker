<p><a href="https://github.com/Daziusm/NimbusFPSUnlocker"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-00-d0fcf381.png"><img src="readme/light-00-aa28e57b.png" width="100.0000%" align="top" alt="fps unlocker: nimbus without the 60 fps limit"></picture></a><a href="https://github.com/Daziusm/NimbusFPSUnlocker/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-01-8fcc2222.png"><img src="readme/light-01-1489a586.png" width="22.6950%" align="top" alt="download"></picture></a><a href="#before-you-use-it"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-02-e885115a.png"><img src="readme/light-02-d121be70.png" width="19.3853%" align="top" alt="read first"></picture></a><a href="#how-it-works"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-03-0775c20a.png"><img src="readme/light-03-67d75f0d.png" width="21.7494%" align="top" alt="how it works"></picture></a><a href="#building"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-04-e1062edd.png"><img src="readme/light-04-3eeba27a.png" width="16.0757%" align="top" alt="build it"></picture></a><a href="https://nimbusrev.xyz"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-05-612060ca.png"><img src="readme/light-05-1efb4c9e.png" width="20.0946%" align="top" alt="nimbus"></picture></a><a href="https://github.com/Daziusm/NimbusFPSUnlocker"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-06-4a025eb3.png"><img src="readme/light-06-ea37e1a0.png" width="100.0000%" align="top" alt=""></picture></a></p>

Nimbus is locked to 60 FPS, even if you have a 240 Hz monitor. This unlocks it. It's a small Windows app that sits in the tray.

## How to use it

<img src="readme/panel.png" width="42%" align="right" alt="The panel, with buttons for 60, 120, 144, 165, 240 and unlimited">

Download `NimbusFPSUnlocker.exe` from [Releases](https://github.com/Daziusm/NimbusFPSUnlocker/releases/latest) and run it. Nimbus can already be open. Pick a limit, ∞ means no limit.

You can close the panel and it keeps working. Click the cloud near the clock to get it back. Right-click it to exit, which also puts the game back to 60.

**Match my monitor** uses your main monitor's refresh rate.

**Save power when tabbed out** drops the game to 30 FPS after a second in another window and goes back when you return.

The big number is how many frames the game drew in the last second.

<br clear="all">

<picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-strip-3755e209.png"><img src="readme/light-strip-f8e423ab.png" width="100%" alt="FPS at each limit: 60 at 60, 120 at 120, 144 at 144, 165 at 165, 239 at 240, and without a limit it is up to your PC"></picture>

Measured in an empty test place in Nimbus Studio. Without a limit, your PC and the game decide how high it goes.

## Before you use it

This isn't an official Nimbus tool. It changes one number in the running game's memory and doesn't hide from Nimbus, so I can't promise it will never get an account in trouble.

Windows may warn you because the exe isn't signed, and your antivirus may complain because it changes another program's memory. If you don't trust the exe, build it yourself.

Some games count frames instead of time and can run too fast above 60 FPS. Pick 60 for those.

If your PC can't reach 60 FPS now, this won't help.

## Linux and phones

It may work on Linux through Wine if you run it in the same prefix as Nimbus. Nobody has tried that yet, so open an issue if you do.

It can't work on Android or iOS. Phones don't let one app change another app's memory.

## Building

You need [Rust](https://rustup.rs) and the Microsoft C++ Build Tools with a Windows SDK.

```
cargo build --release
```

The exe ends up in `target\release`. `cargo test` runs the tests.

## How it works

The engine waits 1/60 of a second between frames and keeps that number in its TaskScheduler. The app finds the TaskScheduler in memory and changes the number. If a Nimbus update moves it, the app changes nothing and tells you after about 30 seconds.

Nimbus sets `DFIntTaskSchedulerTargetFps` to 9999, but its engine is too old to know that flag.

Tested with Nimbus Player 1.1.1.0 and Nimbus Studio 1.1.8.0. Settings are saved in `HKEY_CURRENT_USER\Software\NimbusFPSUnlocker`.

## Credits

MIT license, except for the Nimbus logo, which belongs to the Nimbus team.
