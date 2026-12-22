# Changelog

What Lume Retro OS gained for the player, newest first. Dates are when the work landed in the project. Items marked **(being tested)** are done in the system and still being proved on the consoles.

## December 2026

### Playing together

- 2026-12-22 · **Arcade, CPS-1, CPS-2 and Neo Geo** matches between a GA36 and an R36S, on the same emulator and the same game files as playing alone (one save state format on both consoles) **(being tested)**
- 2026-12-22 · A game set to an emulator that cannot play a match (a faster one chosen for that game) plays the match on its system's emulator; playing alone keeps your choice **(being tested)**
- 2026-12-22 · Sega CD, 32X and PlayStation matches are **paused**: the console that hosts them does not reach full speed yet, so they are not offered until that is fixed
- 2026-12-21 · **Play with another console** over a USB-C to USB-C cable: invite from the game menu, or call the other console from the Fn menu with the game open; one way to play for every system **(being tested)**
- 2026-12-21 · Game Boy Advance link cable that connects **by itself** when the game enters its link room, without restarting the game **(being tested)**
- 2026-12-21 · Game Boy and Game Boy Color link cable that connects by itself too, when both games enter their link menu **(being tested)**
- 2026-12-21 · **Join without the game** (Game Boy Advance single-cartridge mode): the other console does not need the game, it receives it over the cable in about 2 minutes; it needs `gba_bios.bin` in the card's bios folder, otherwise a "The GBA BIOS is missing" notice shows **(being tested)**
- 2026-12-21 · **Super Nintendo** matches now work between a GA36 and an R36S (one save state format on both consoles) **(being tested)**
- 2026-12-21 · Fix: after the cable drops, each game goes on alone at normal speed (it used to run far too fast on the console that lost the other) **(being tested)**
- 2026-12-21 · Game Boy Advance link: more reliable transfers for games that exchange a lot of data, and the normal link mode between two consoles **(being tested)**
- 2026-12-21 · Nintendo 64 multiplayer between two consoles **(being tested)**
- 2026-12-21 · Two R36S on the same cable find each other **(being tested)**
- 2026-12-21 · Every match runs in performance mode, and the console tells when the other one needs an update or the cable has no power **(being tested)**
- 2026-12-20 · Game Boy and Game Boy Color link cable between two consoles **(being tested)**
- 2026-12-20 · Two-player games (NES, Super Nintendo, Master System, Mega Drive, PC Engine, arcade) between two consoles **(being tested)**
- 2026-12-20 · A copy of the save is kept before every match (the last 5), and you can go back to one from Save states **(being tested)**
- 2026-12-20 · Play through a PC: both consoles on the PC's USB cables, the PC relays the match
- 2026-12-20 · **USB** in Settings: turn the PC's access over the cable on or off
- 2026-12-21 · Master System, Mega Drive and SG-1000 matches between a GA36 and an R36S (one save state format on both) **(being tested)**

### Tools for developers

- 2026-12-21 · **`lume-ctl`** on the console (and `lume dev ctl` on the PC): the state of every service, its events live, and requests to it, all on one fixed contract; nothing of it runs unless called
- 2026-12-21 · Automated tests for playing together: the whole flow on a PC with no device (`cargo test -p lume-link --test e2e`), and a suite that plays one match per system on both consoles from the PC (`tests/device/link_suite.py`)

### Screenshots

- 2026-12-21 · **Screenshots** in the Dock: see the pictures taken with Fn+Y, page through them full screen and delete them **(being tested)**

### Card and system

- 2026-12-21 · **Install on card 2**: format a card in slot 2 and install Lume for both consoles on it, with the games partition up to its end
- 2026-12-21 · "Optimize now" also repairs the system partition of the card
- 2026-12-21 · One emulator per system, chosen to run well on both consoles (arcade keeps its alternatives)
- 2026-12-19 · New base: Alpine 3.25 and a newer Linux kernel, with the newest stable graphics drivers
- 2026-12-19 · **About** in Settings: system version, kernel, libraries and the full package list
- 2026-12-19 · **Suspend when idle**: the console sleeps by itself after a while in the launcher (never during a game)
- 2026-12-19 · Fix: the R36S no longer freezes a few seconds after closing a game that used overclock
- 2026-12-18 · **Expand to the end of the card**: the games partition grows into unused space, keeping games and saves
- 2026-12-17 · SDL3 for the launcher and the apps, with compatibility for SDL2 programs

### Performance

- 2026-12-19 · **Overclock** (the factory clocks) and **Performance mode**, for all games or per game, off by default
- 2026-12-19 · Battery protection: stop charging at a chosen level to make the battery last longer **(being tested)**
- 2026-12-20 · Faster graphics: the project's own Mesa build, Vulkan on the R36S, faster shaders on both consoles
- 2026-12-20 · Emulators built for each console's processor, measured against the originals

### New systems and games

- 2026-12-20 · **PSP** (PPSSPP, with Vulkan on the R36S) and **Nintendo 64** on both consoles
- 2026-12-14 · **Doom** in RetroArch on both consoles (Doom, Doom II, Final Doom, Freedoom)
- 2026-12-14 · PortMaster ports run more reliably, isolated from the system libraries
- 2026-12-02 · PortMaster ports that need glibc

### Launcher

- 2026-12-12 · **Wi-Fi** in Settings: networks, password keyboard, WPS button, a network from a file on the card, SSH over Wi-Fi
- 2026-12-12 · **Bluetooth** in Settings: headphones and controllers, pair buttons, reconnection, forget all
- 2026-12-12 · **Boot logo with a progress bar**; R2 shows the boot text at any moment
- 2026-12-12 · **Loading screens** with a progress bar when a game opens and closes, and for long tasks
- 2026-12-12 · **Full RetroArch menu** option in Settings → Games, and "Open RetroArch"
- 2026-12-12 · Brightness warning zone on the GA36 panel
- 2026-12-02 · Save state pictures in the shape of the screen
- 2026-12-01 · **More save state slots**: a slot list with pictures and delete, Fn+◀▶ to change slot, Save and Load in the Fn menu, notices on screen
- 2026-12-01 · Console colors in the Dock and the **Lume Brands** theme (your own colored logos on the card)
- 2026-12-01 · Fn hint in the middle of the bottom bar
- 2026-11-30 · **Clock** on screen and **Set the time**
- 2026-11-30 · RetroArch follows the launcher's language

## November 2026

- 2026-11-23 · **Ports** folder with PortMaster ports
- 2026-11-23 · Atari 2600
- 2026-11-22 · The center button of an external controller works as its Fn
- 2026-11-19 · TurboGrafx-16, TurboGrafx-CD and CPS-3
- 2026-11-19 · Each console's emulator tuned and measured on the device
- 2026-11-19 · **Fn as the system button** during a game: tap for the Lume menu, hold for the shortcuts, Fn+R1/L1 save and load state, Fn+Y photo, Fn+X status bar
- 2026-11-19 · Battery-friendly clocks that follow each game's load
- 2026-11-19 · Fixes on the devices: screen, sound, buttons, power off and suspend with the power button
- 2026-11-16 · Choose the screen (device tree) at boot: automatic, from a list with Vol−, or forced from the PC
- 2026-11-15 · **The Lume launcher**: Dock of consoles, game grid with covers, game menu, favorites, search, Settings
- 2026-11-14 · Access from the PC over the USB cable (files and network), Wi-Fi and Bluetooth adapters, update without removing the card
- 2026-11-13 · **One card for the GA36 and the R36S**
- 2026-11-11 · Arcade and Sega systems with their own folders
- 2026-11-11 · First Lume Retro OS: Alpine Linux and RetroArch on the GA36
