# Lume Retro OS: user manual

> **Why Lume exists**
>
> - **One system for every R36S.** The R36S comes in many hardware variants (other screens, other boards, clones like the GA36). Lume wants to be a single system for all of them, with **one card that boots both consoles** (GA36 and R36S) without rewriting it.
> - **Made for playing, so that every child can play.** A light system, truly optimized for games, that gets the most out of an inexpensive console and is easy on the battery.
>
> Lume Retro OS was created by artificial intelligence (Claude, by Anthropic) under the supervision of the developer Douglas Panhota. Every part was asked for, reviewed and tested on the consoles by him.

Lume Retro OS is the system of the R36S and GA36 handheld consoles. It starts straight into the list of consoles, opens each game in the right emulator and comes back to the same place when the game ends.

![The console list](images/en/dock.png)

The pictures in this manual come from the screen prototype, at 640x480, with sample games. On the console, details (numbers, names, theme colors) may differ a little.

## What Lume is

Lume Retro OS is a free operating system for inexpensive retro handheld consoles of the R36S family. It replaces the factory system on the card: it starts fast, shows your games by console, picks the best emulator for each system by itself and leaves the device ready to play, with no technical menus. Underneath it is a light Linux (stable Alpine) with RetroArch and emulators tuned for each console's processor.

**What it brings:**

- a list of consoles and games with covers, search, favorites and recents;
- one emulator per system, chosen and tuned for your console (arcade keeps alternatives, because some boards only run on one of them);
- save states, save copies, photos (Fn+Y) and the Fn menu during a game;
- power management that cares for the battery, with a performance mode for heavy games (PSP and N64 come with it on);
- playing with another console over a USB-C cable: the link cable of GB, GBC and GBA, and two-player matches on the other systems;
- updates over the PC cable without taking the card out, and card maintenance on the console itself.

**Compatible consoles:**

| Console | Processor | Status |
|---|---|---|
| R36S "V5" | Rockchip RK3326 | compatible, tested on the device |
| GA36 (GA36-MB V1.2 board, an R36S clone) | Allwinner A33 | compatible, tested on the device (both screen variants) |
| Other R36S variants (other panels and RK3326 boards) | Rockchip RK3326 | being tested: the system ships the factory screen settings of those variants and picks the one that works by itself (see "Boot and choosing the screen", below) |

The **same card** boots on any of them: you can move the card from one console to the other.

## For players

1. [Getting started and buttons](en-Getting-started-and-buttons): power on and off, suspend, the buttons and the Fn shortcuts.
2. [Boot and choosing the screen (DTB)](en-Boot-and-choosing-the-screen-DTB): what you see at power on and how to choose the screen of your model.
3. [Console and game lists](en-Console-and-game-lists): the Dock, the game grid, search and favorites.
4. [Tamagotchi](en-Tamagotchi): looking after the pet, the console's time and the Paradise.
5. [Game menu](en-Game-menu): start, save states, emulator, aspect, smoothing and performance per game.
6. [Fn menu during a game](en-Fn-menu-during-a-game): end, reset, save and load state, controls, status bar.
7. [Effects the games counted on](en-Effects-the-games-counted-on): transparencies and slow screens, and how to turn them off.
8. [Save states and save copies](en-Save-states-and-save-copies): the slots and the copies kept before each match.
9. [Photos](en-Photos): the pictures taken with Fn+Y.
10. [Storage](en-Storage): copy, move and delete games, saves and save states.
11. [Settings](en-Settings): every item, from Wi-Fi to Games.
12. [Play with another console](en-Play-with-another-console): two consoles on one USB-C cable.
13. [Play with another console through the PC](en-Play-with-another-console-through-the-PC): both consoles on a PC's cables.
14. [Update over the PC cable](en-Update-over-the-PC-cable): a new version without taking the card out.
15. [Changelog](Changelog): what has been done, month by month.

## For developers

16. [Development](en-Development): how to build the image, what it contains and every `lume` command.
17. [Video drivers](en-Video-drivers): what the driver of a new console needs, and how to check it.

Other languages: [Português](pt-Home) · [Español](es-Home)
