# Fn menu during a game

## The Lume menu (tap Fn)

With a game open, **tapping Fn** pauses the game and opens the Lume menu over it. Another tap on Fn (or B) closes it and the game goes on. With the menu open, the buttons do not reach the game.

![Lume menu over the game](images/en/ingame-menu.png)

| Line | What it does |
|---|---|
| **End game** | closes the game and goes back to the launcher (asks for confirmation) |
| **Reset** | restarts the game from the beginning (asks for confirmation) |
| **Call another console** / **Look for another console** | only in games that link with another console; see [Play with another console](en-Play-with-another-console) |
| **Controls** | only on MSX, MSX2 and ColecoVision: the key of each button in this game (see below) |
| **Save state** | closes the menu and saves the state in the current slot |
| **Load state** | closes the menu and loads the state of the current slot |
| **◀ Slot N ▶** | the current slot, with its date and time on the right (or "Empty"); ◀ ▶ change the slot |

The title shows the game name and the time. The menu remembers the last line used while the game is open.

![The current slot](images/en/ingame-menu-slot.png)

Confirmations follow the usual rule: **Yes** on top, **No** below with the focus.

![End confirmation](images/en/ingame-end-confirm.png)

If the emulator hangs, the tap on Fn shows **Force close**. In a Port or a LÖVE game the menu only has **End game**.

## Controls (MSX, MSX2 and ColecoVision)

> **Being tested.**

These machines had a keyboard or a keypad. The **Controls** line shows the key of each button **in this game**.

![The list of buttons](images/en/ingame-controls.png)

- **A** on a button opens the keys; the d-pad chooses, **A** saves and **B** goes back.
- A changed button gets a dot; **X** gives it the default back.
- **Back to default**, at the end of the list, undoes every change of the game (asks for confirmation).

![Choosing the key](images/en/ingame-controls-key.png)

The choice holds at once and is kept for the game, even if the file is renamed or moved. Lume already brings **ready-made maps** for a number of well-known games. The line does not show in a match with another console (the map you chose before holds) nor in `.7z` games (use `.zip`).

**MSX default** (the d-pad moves both the joystick and the arrow keys):

| Button | A | B | X | Y | Start | L1 | R1 | L2 | R2 | L3 | R3 | Select |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Key | button 1 and space | button 2 | M | N | F1 | F2 | F3 | F4 | F5 | 1 | Enter | on-screen keyboard |

**ColecoVision default:**

| Button | A | B | X | Y | Start | Select | L1 | R1 | L2 | R2 | Right stick ▲ ▼ ◀ ▶ | L3, R3 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Key | button 1 | button 2 | 2 | 3 | 1 | * | 4 | # | 5 | 6 | 7, 8, 9, 0 | buttons 3 and 4 |

## Shortcuts (hold Fn)

Holding Fn shows, over the game, the list of the shortcuts that work in it, with the current slot. Releasing hides it. The game does not pause.

![Fn shortcuts](images/en/ingame-fn-hint.png)

| Shortcut | What it does |
|---|---|
| Fn + B | RetroArch menu (open and close), with the Full menu on |
| Fn + R1 | saves the state in the current slot |
| Fn + L1 | loads the state of the current slot |
| Fn + ◀ ▶ | changes the current slot |
| Fn + Y | picture of the game screen |
| Fn + X | status bar |
| Fn + Start | ends the game at once |
| Fn + Volume | brightness |

## Notices on screen

After saving, loading or changing slot, a notice shows in the bottom corner, over the game, which keeps running:

| Notice | When |
|---|---|
| **State saved** · Slot N · time, with the new picture | saved |
| **State loaded** · Slot N · date | loaded |
| **◀ Slot N ▶** · date or "Empty" | changed slot |
| **Nothing to load** | the slot is empty |
| **Could not save** · card error | the file did not change |
| **Could not save** · card full | there is no room left on the card |

![State saved](images/en/ingame-state-saved.png)

![Slot changed](images/en/ingame-slot.png)

![Nothing to load](images/en/ingame-nothing-to-load.png)

## Status bar (Fn + X)

A strip at the top with the game's numbers: frames per second, CPU use and clock, GPU use, memory, temperature and battery (level, power draw and time left; while charging, the time until full). It stays on in the next games until another Fn + X.

![Status bar](images/en/ingame-status-bar.png)

## Brightness and volume in a game

Volume + / − and Fn + Volume show the volume line (right) or the brightness line (left), as in the launcher.

![Brightness in a game](images/en/ingame-brightness.png)

## The RetroArch menu (Fn + B)

RetroArch's own menu is hidden. To open it with Fn + B, turn on **Settings → Games → Full menu**. In a game with several discs (`.m3u`), Fn + B opens the **Quick Menu** anyway, to change the disc.
