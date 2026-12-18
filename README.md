<p><a href="https://github.com/Daziusm/ChronoFPSUnlocker"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-00-85bd2473.png"><img src="readme/light-00-abbbf422.png" width="100.0000%" align="top" alt="fps unlocker: chrono without the 60 fps limit"></picture></a><a href="https://github.com/Daziusm/ChronoFPSUnlocker/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-01-f23e3db1.png"><img src="readme/light-01-bf674639.png" width="22.6950%" align="top" alt="download"></picture></a><a href="#before-you-use-it"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-02-20acca83.png"><img src="readme/light-02-a7d39216.png" width="19.3853%" align="top" alt="read first"></picture></a><a href="#how-it-works"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-03-a18363e0.png"><img src="readme/light-03-a0167642.png" width="21.7494%" align="top" alt="how it works"></picture></a><a href="#building"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-04-eed81922.png"><img src="readme/light-04-888eea3e.png" width="15.6028%" align="top" alt="build it"></picture></a><a href="https://www.chronorev.com"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-05-e809d8f3.png"><img src="readme/light-05-52aa6362.png" width="20.5674%" align="top" alt="chrono"></picture></a><a href="https://github.com/Daziusm/ChronoFPSUnlocker"><picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-06-d7a80a21.png"><img src="readme/light-06-f61324f0.png" width="100.0000%" align="top" alt=""></picture></a></p>

Chrono (Nimbus before the rebrand) is locked to 60 FPS, even if you have a 240 Hz monitor. This unlocks it. It's a small Windows app that sits in the tray.

## How to use it

<img src="readme/panel.png" width="42%" align="right" alt="The panel, with buttons for 60, 120, 144, 165, 240 and unlimited">

Download `ChronoFPSUnlocker.exe` from [Releases](https://github.com/Daziusm/ChronoFPSUnlocker/releases/latest) and run it. Chrono can already be open. Pick a limit, ∞ means no limit.

You can close the panel and it keeps working. Click the C near the clock to get it back. Right-click it to exit, which also puts the game back to 60.

**Match my monitor** uses your main monitor's refresh rate.

**Save power when tabbed out** drops the game to 30 FPS after a second in another window and goes back when you return.

The big number is how many frames the game drew in the last second.

<br clear="all">

<picture><source media="(prefers-color-scheme: dark)" srcset="readme/dark-strip-abbad837.png"><img src="readme/light-strip-f2b8d847.png" width="100%" alt="FPS at each limit: 60 at 60, 120 at 120, 144 at 144, 165 at 165, 239 at 240, and without a limit it is up to your PC"></picture>

Measured in an empty test place. Without a limit, your PC and the game decide how high it goes.

## Before you use it

This isn't an official Chrono tool. It changes one number in the running game's memory and doesn't hide from Chrono, so I can't promise it will never get an account in trouble.

Windows may warn you because the exe isn't signed, and your antivirus may complain because it changes another program's memory. If you don't trust the exe, build it yourself.

Some games count frames instead of time and can run too fast above 60 FPS. Pick 60 for those.

If your PC can't reach 60 FPS now, this won't help.

## Linux and phones

It may work on Linux through Wine if you run it in the same prefix as Chrono. Nobody has tried that yet, so open an issue if you do.

It can't work on Android or iOS. Phones don't let one app change another app's memory.

## Building

You need [Rust](https://rustup.rs) and the Microsoft C++ Build Tools with a Windows SDK.

```
cargo build --release
```

The exe ends up in `target\release`. `cargo test` runs the tests.

## How it works

The engine waits 1/60 of a second between frames and keeps that number in its TaskScheduler. The app finds the TaskScheduler in memory and changes the number. If a Chrono update moves it, the app changes nothing and tells you after about 30 seconds.

Chrono sets `DFIntTaskSchedulerTargetFps` to 9999, but its engine is too old to know that flag.

Tested with Chrono Player 1.0.0.0. Settings are saved in `HKEY_CURRENT_USER\Software\ChronoFPSUnlocker`.

## Credits

MIT license, except for the Chrono logo, which belongs to the Chrono team.
