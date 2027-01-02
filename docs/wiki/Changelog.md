# Changelog

What Lume Retro OS gained for the player, newest first. Dates are when the work landed in the project. Items marked **(being tested)** are done in the system and still being proved on the consoles.

## January 2027

### Picture

- 2027-01-02 · **Game Gear**, **Neo Geo Pocket** and **WonderSwan**: what a game blinks to look transparent stays steady, also when it blinks two frames on and two off; **Screen type** in the options of the console and of the game has two other looks **(being tested)**

## December 2026

### Retro consoles and games

- 2026-12-31 · **Borders** closer to each handheld: straight sides where the picture reaches the edge of the screen, with its lamps, buttons and labels **(being tested)**
- 2026-12-31 · **Game Boy**: the games have the green screen of the first Game Boy; **GB Colorization** in the core options goes back to gray **(being tested)**
- 2026-12-31 · **Game Boy Color** and **Game Boy Advance**: the strong colors are a little softer and keep their hue; **Soft Colors** in the core options has two stronger levels and turns it off **(being tested)**
- 2026-12-31 · **Game Boy Color**: no more washed colors; **Color Correction** in the core options brings back the look of the old screen **(being tested)**
- 2026-12-29 · **Arcade**: the games of one Data East board (deco32) run faster in FBNeo, which no longer spends time on the game's own wait for the next frame; **Skip Wait Loop** in the core options turns it off. For a match of these games, both consoles need the same version of the system **(being tested)**
- 2026-12-28 · The **RetroArch menu** is hidden during a game and lighter on memory; **Full menu** in Settings → Games brings it back **(being tested)**
- 2026-12-28 · **Borders** that look like the handheld around the game, in place of the black bars; the game keeps its size **(being tested)**
- 2026-12-27 · **Turbo** on the systems with two buttons on the front (NES, Master System, Game Boy, GBA, Neo Geo Pocket, TurboGrafx...): hold Y to repeat B and X to repeat A **(being tested)**
- 2026-12-27 · The **Ports** list is called **PortMaster**, with its logo: that is the format a port must follow
- 2026-12-27 · **Tamagotchi**: an emulator for several generations (P1, P2, Angel, Connection, the color ones, Paradise), with the time away lived in the background by the menu **(being tested)**
- 2026-12-27 · **Tamagotchi** (first model): the pet is kept when the game closes and lives by the console clock while away; if the console lost the time, a notice asks to set it and the game does not start **(being tested)**
- 2026-12-26 · **MSX** and **MSX2** (two lists) and **ColecoVision**, with zipped games; MSX cartridges open with the free C-BIOS, and a notice names the BIOS files a game lacks **(being tested)**
- 2026-12-26 · **Controls** in the Fn menu of MSX, MSX2 and ColecoVision: the key of each button per game, ready-made maps and back to default **(being tested)**
- 2026-12-26 · **WonderSwan / WonderSwan Color**, with the picture turning by itself for vertical games **(being tested)**
- 2026-12-26 · **Neo Geo Pocket** and **Neo Geo Pocket Color**, two lists **(being tested)**

### Picture

- 2026-12-30 · **The slow screen** of the Game Boy and the Game Boy Color is now the emulator's LCD Ghosting: what a game draws on every other frame flickers with about a third of the strength; Simple, in the core options, takes that flicker away **(being tested)**
- 2026-12-28 · **Smoothing** is Soft from the start on every console of RetroArch, except the Atari 2600 and the monochrome Tamagotchi models **(being tested)**
- 2026-12-28 · No more **Shader** line in the game and console options: the image has no shaders to choose
- 2026-12-28 · **The slow screen** of the Game Boy and the Game Boy Color, on by default: what a game draws on every other frame to look transparent stops blinking **(being tested)**
- 2026-12-27 · **NES**: sprites that games draw by turns are steady, with no trail **(being tested)**
- 2026-12-27 · **Smoothing** in the game and console options: Off or Soft (Soft from the start on the small pictures and Doom) **(being tested)**
- 2026-12-26 · **Effects the games counted on**, on by default: slow handheld screens (Game Gear, Neo Geo Pocket, WonderSwan), the tube TV phosphor (MSX, ColecoVision), dithering (Mega Drive, Sega CD, 32X), flickering objects (Atari 2600) and shadows drawn on every other frame (Neo Geo, CPS-2); each can be turned off **(being tested)**

### System

- 2026-12-31 · **Storage**, a new entry in the Dock: copy, move and delete games, saves and save states, between the two cards or on one. A move deletes the original only after the copy was read back and matched **(being tested)**
- 2026-12-29 · **Games of both cards in one list**: a game that is on both shows twice, marked **SD1** and **SD2**, each with its own save and favorite **(being tested)**
- 2026-12-27 · The game's save also reaches the card while you play, and is replaced whole, so a battery running out does not take it **(being tested)**
- 2026-12-24 · **Faster boot**: the console list in about 8 s on the GA36 and 10 s on the R36S, from the start of the system
- 2026-12-23 · **Low battery notice** over any game **(being tested)**
- 2026-12-23 · The consoles in the Dock are in alphabetical order

### Playing together

- 2026-12-26 · Matches for **MSX, MSX2 and ColecoVision**, and the link cable of the **Neo Geo Pocket** (and Color) and the **WonderSwan** **(being tested)**
- 2026-12-26 · The R36S looks for the other console by itself and lets go of an old connection **(being tested)**
- 2026-12-26 · An **invitation arrives over any open game**, and a running game can host it; **Play with another console** in the launcher looks on the cable when no console was found yet
- 2026-12-23 · **32X** matches are back, between a GA36 and an R36S
- 2026-12-23 · **LÖVE** games can play a match through the launcher's invitation
- 2026-12-23 · An invitation goes straight into the game of the same name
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
