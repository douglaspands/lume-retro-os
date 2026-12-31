# Console and game lists

## The Dock

The Dock is the first screen: a row of icons that turns with ◀ ▶. Under the focused icon you see its name and how many games it has. **A** enters.

![The Dock](images/en/dock.png)

The order is:

- **Favorites** (the star), always first;
- the **consoles that have games** on the card, in alphabetical order (a console without games does not show). Each console has its color and its short name; the "Lume Brands" theme shows the brand color and the logos you put on the card;
- **Screenshots**, with the pictures taken in games, only when there is at least one (see [Photos](en-Photos));
- **Storage** (the card), to copy, move and delete games and saves (see [Storage](en-Storage));
- **Settings** (the gear), last.

![Favorites in the Dock](images/en/dock-favorites.png)

At the top are Wi-Fi and Bluetooth (when on), the clock and the battery. At the bottom, the button hints, with **Fn Menu** (a tap on Fn opens the system menu).

## The game grid

![The game grid](images/en/games.png)

- The d-pad moves the focus; **L1 / R1** jump through the list (further if repeated fast).
- Below you see the focused game's name and its position in the list.
- **A** opens the [game menu](en-Game-menu).
- **B** goes back to the Dock.
- A game with its own option (its own emulator, aspect or smoothing) gets a dot in the corner of the cover.

**With two cards** (being tested), the games of both show in the same list. A game that is on both shows twice, side by side, with **SD1** or **SD2** on the cover and after the name: each has its own save, its own save states and its own favorite. A game that is on one card only has no mark. If you take card 2 out, its games leave the list and the focus goes to the same game on SD1 or to a neighbor.

Covers and names come from the EmulationStation lists (`gamelist.xml` and each console's image folder), if you have them on the card; without them, Lume draws a cover with the file name.

## Search (X)

**X** in the grid opens the on-screen keyboard. Type part of the name: the search ignores case and accents and needs all the words. **OK** or **B** closes the keyboard and leaves the list filtered; **B** again clears the search.

![Search](images/en/games-search.png)

## Console options (Y)

**Y** in the grid opens the options of the whole console: the default for all its games.

![Console options](images/en/console-options.png)

- **Emulator**, **Aspect**, **Smoothing** and **Performance**: ◀ ▶ change the value. They hold for every game of the console that has no choice of its own.
- **Clear game options**: erases the choices made game by game on this console (the number says how many games have one). It asks first, with the focus on Cancel; with card 2 in use it shows the count of each card and clears both. Saves and states stay.

Who wins is always: **the game**, then **the console**, then **Lume's default**.

For each console, Lume picks one emulator that runs well on both devices. Only the arcade boards and the Nintendo 64 have alternatives, because some games only run on one of them.

## New consoles

> **Being tested.** These consoles are in the system and are still being proved on the devices.

| Console | Folder in `ROMS/roms/` | Files | BIOS |
|---|---|---|---|
| MSX | `msx` | `.rom` `.mx1` `.dsk` `.cas` `.m3u` `.zip` `.7z` | cartridges need none; disks and tapes need the original |
| MSX2 (and MSX2+) | `msx2` | `.rom` `.mx2` `.dsk` `.cas` `.m3u` `.zip` `.7z` | as on the MSX |
| ColecoVision | `colecovision` | `.col` `.zip` `.7z` | **`coleco.rom`**, required |
| WonderSwan and WonderSwan Color | `wonderswan` | `.ws` `.wsc` `.zip` `.7z` | none needed |
| Neo Geo Pocket | `ngp` | `.ngp` `.zip` `.7z` | none needed |
| Neo Geo Pocket Color | `ngpc` | `.ngc` `.ngpc` `.npc` `.zip` `.7z` | none needed |
| Tamagotchi | `tamagotchi` | see [Tamagotchi](en-Tamagotchi) | none needed |

A zipped game works: one game per package (a text file next to it does no harm). A game on several disks needs an `.m3u` that lists the disks.

### MSX and ColecoVision BIOS

Lume does not ship the original BIOS files; you supply them yourself. They go loose in the `ROMS/bios/` folder, with no subfolder.

- **An MSX cartridge** opens without copying anything, with the free C-BIOS that comes with the system. If the original BIOS is in `bios/`, it is used first.
- **Disks and tapes** need the original BIOS. One of these sets, complete, is enough:
  - MSX2+: `MSX2P.rom` and `MSX2PEXT.rom` (disk: also `PANASONICDISK.rom`);
  - MSX2: `MSX2.rom` and `MSX2EXT.rom` (disk: also `PHILIPSDISK.rom`);
  - MSX: `MSX.rom` (disk: also `PHILIPSDISK.rom`); it does not serve the MSX2 list.
- `MSX2PMUS.rom` is optional (FM sound).
- **ColecoVision** needs `coleco.rom` for every game: there is no free one.

**With two cards**, the BIOS can be in the `bios/` folder of either one and serves the games of both. Lume uses the one of card 1 and, if it lacks what the game asks for, the one of card 2. The files of one set all have to be on the same card.

If a file is missing, a notice shows instead of the game, with the missing names; **OK** (A or B) goes back to the list. For a disk or tape inside a `.7z` the notice does not show.

![MSX files are missing](images/en/bios-missing.png)

On the MSX, MSX2 and ColecoVision you can choose the key of each button, game by game: see [Controls](en-Fn-menu-during-a-game).

### WonderSwan: horizontal and vertical games

The WonderSwan has games played with the handheld upright. Lume **turns the picture by itself**; **Select** (on release) turns it too.

| Button | Horizontal game | Vertical game |
|---|---|---|
| D-pad | X pad | direction on the picture (Y) |
| Right stick | second pad (Y) | X pad |
| A, B | A, B | X3, X4 |
| Y, X | nothing | X1, X2 |
| L1, R1 | Y4, Y2 | A, B |
| L2, R2 | Y3, Y1 | nothing |
| Start | Start | Start |

### Neo Geo Pocket: the buttons

The d-pad and the left stick move. **B** (the bottom one) is the handheld's A, **A** (the right one) is its B, and **Start** is Option. The others do nothing.

## PortMaster: PC games on the console

The **PortMaster** list is for ports, PC games adapted to handhelds. The name tells the format they must follow: the one of [PortMaster](https://portmaster.games). A PC game copied as it is does not open.

Each port has two parts, side by side in the folder `ROMS/roms/ports/`:

| What | Example | What it is for |
|---|---|---|
| a `.sh` file | `My Game.sh` | it is what the list shows, and it opens the game |
| a folder | `mygame/` | the program, its data and `port.json`, which tells what the port needs |

- The `.sh` goes directly in `ports/`: inside a subfolder it is not listed.
- The port needs a build for the processor of the console: `aarch64` on the R36S, `armhf` on the GA36.
- Some ports ask for the files of the original game, which you copy to the port's folder; its page on the PortMaster site tells which.

If the port does not fit the console or a part of it is missing, a notice on the screen tells why.

## Favorites

In the [game menu](en-Game-menu), **Add to favorites** puts the game in the Dock's Favorites; **Remove from favorites** takes it out.
