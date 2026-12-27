# Save states and save copies

There are two kinds of save:

- **The game save** is what the game itself writes (the cartridge battery, the memory card). Lume writes it to the card when the game closes and also during the game, a few seconds after it changes, so that a battery running out does not take the progress (being tested). It moves from one console to the other.
- **A save state** is a snapshot of the moment in the game, which the emulator saves and loads at any time, in a **slot**. A save state only works in the emulator that saved it and may not move between the GA36 and the R36S.

## The save state list

In the [game menu](en-Game-menu), **Start from save state** opens the list of the game's slots, with each one's picture and the big picture of the focused slot.

![Save states](images/en/savestates.png)

- **New slot**: starts the game from the beginning, saving to the next free slot (Fn + R1 saves there).
- **Auto**: the state saved by itself when leaving the game.
- **Slot 1, Slot 2…**: the states you saved, with date and time.
- **A** opens the game in the focused state, **X** deletes the slot, **B** goes back.

![Start in a new slot](images/en/savestates-new.png)

Deleting asks for confirmation ("Delete" on top, **No** with the focus). The state and its picture leave the card.

![Delete a slot](images/en/savestates-delete.png)

## The current slot in a game

With the game open, the **current slot** is the one Fn + R1 (save), Fn + L1 (load) and the lines of the [Fn menu](en-Fn-menu-during-a-game) use. The game opens in the slot it was started from, or in Slot 1. **Fn + ◀ ▶** (or ◀ ▶ on the "◀ Slot N ▶" line of the menu) change the slot: up to one empty slot after the last used one, and back to Slot 1.

## Save copies (before playing with another console)

Before each match with another console, Lume keeps a **copy of the game's save** (the last 5). If the match spoils your progress, you can go back.

1. In the game menu, open **Start from save state**; the last line is **Copies of the save**, with the date of the newest.
2. **A** opens the list, newest on top.

![Save copies](images/en/link-copies.png)

3. **A** on a copy asks **Go back to this copy?** (the action on top, **No** with the focus). Confirming swaps the current save for the copy's, and the current one becomes a new copy: the swap can be undone.

![Go back to a copy](images/en/link-restore.png)

## Where they are on the card

- Game saves: `ROMS/saves/`
- Save states and their pictures: `ROMS/states/`
- Save copies: `ROMS/saves/.link-copies/`

To keep everything on a PC, copy these folders.
