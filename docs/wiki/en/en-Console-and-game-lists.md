# Console and game lists

## The Dock

The Dock is the first screen: a row of icons that turns with ◀ ▶. Under the focused icon you see its name and how many games it has. **A** enters.

![The Dock](images/en/dock.png)

The order is:

- **Favorites** (the star), always first;
- the **consoles that have games** on the card (a console without games does not show). Each console has its color and its short name; the "Lume Brands" theme shows the brand color and the logos you put on the card;
- **Screenshots**, with the pictures taken in games, only when there is at least one (see [Photos](en-Photos));
- **Settings** (the gear), last.

![Favorites in the Dock](images/en/dock-favorites.png)

At the top are Wi-Fi and Bluetooth (when on), the clock and the battery. At the bottom, the button hints, with **Fn Menu** (a tap on Fn opens the system menu).

## The game grid

![The game grid](images/en/games.png)

- The d-pad moves the focus; **L1 / R1** jump through the list (further if repeated fast).
- Below you see the focused game's name and its position in the list.
- **A** opens the [game menu](en-Game-menu).
- **B** goes back to the Dock.
- A game with its own option (its own emulator, aspect or shader) gets a dot in the corner of the cover.

Covers and names come from the EmulationStation lists (`gamelist.xml` and each console's image folder), if you have them on the card; without them, Lume draws a cover with the file name.

## Search (X)

**X** in the grid opens the on-screen keyboard. Type part of the name: the search ignores case and accents and needs all the words. **OK** or **B** closes the keyboard and leaves the list filtered; **B** again clears the search.

![Search](images/en/games-search.png)

## Console options (Y)

**Y** in the grid opens the options of the whole console: the default for all its games.

![Console options](images/en/console-options.png)

- **Emulator**, **Aspect**, **Smoothing**, **Shader** and **Performance**: ◀ ▶ change the value. They hold for every game of the console that has no choice of its own.
- **Clear game options**: erases the choices made game by game on this console (the number says how many games have one).

Who wins is always: **the game**, then **the console**, then **Lume's default**.

For each console, Lume picks one emulator that runs well on both devices. Only the arcade boards and the Nintendo 64 have alternatives, because some games only run on one of them.

## Favorites

In the [game menu](en-Game-menu), **Add to favorites** puts the game in the Dock's Favorites; **Remove from favorites** takes it out.
