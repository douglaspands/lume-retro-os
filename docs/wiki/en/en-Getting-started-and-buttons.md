# Getting started and buttons

## Power on

1. Put the Lume card in slot 1 (the same card works in the GA36 and the R36S).
2. Press the power button. The Lume logo appears with a progress bar (see [Boot and choosing the screen](en-Boot-and-choosing-the-screen-DTB)).
3. After a few seconds the console list, the **Dock**, opens.

![The Dock](images/en/dock.png)

To add games: on a PC, copy each game into its console's folder on the card, `ROMS/roms/<system>/` (for example `ROMS/roms/snes/`). The `ROMS` partition opens on any PC. The lists refresh by themselves at boot, or with **Settings → Games → Refresh lists**.

## Buttons in the launcher

| Button | In the Dock | In the game grid | In menus |
|---|---|---|---|
| D-pad | turns the Dock | moves the focus | up and down; ◀ ▶ change the value |
| A | enters the item | opens the game menu | selects |
| B | — | clears the search; without one, back to the Dock | back or close |
| X | — | search by name | — |
| Y | — | console options | — |
| L1 / R1 | — | jump through the list | — |
| Volume + / − | volume, on any screen and in any game | | |

Lists wrap around: down on the last item goes to the first.

## The Fn button

Fn is the system button, like the center button of a modern controller. It has three gestures:

- **Tap**: opens and closes the menu (the system menu in the launcher, the [game menu](en-Fn-menu-during-a-game) during a game).
- **Hold** (half a second): shows the shortcuts of that screen; releasing hides them.
- **Hold + another button**: runs the shortcut.

![Holding Fn in the launcher](images/en/fn-hint-launcher.png)

### Fn shortcuts

| Shortcut | Where | What it does |
|---|---|---|
| Fn + Volume + / − | any screen and game | screen brightness, in 5% steps |
| Fn + Start | in a game | ends the game at once and goes back to the launcher (also with the menu open) |
| Fn + R1 | in a game | saves the state in the current slot |
| Fn + L1 | in a game | loads the state of the current slot |
| Fn + ◀ / ▶ | in a game | previous / next slot |
| Fn + Y | in a game | takes a picture of the game screen (see [Photos](en-Photos)) |
| Fn + X | in a game | shows or hides the status bar |
| Fn + B | in a game | opens and closes the RetroArch menu, with **Settings → Games → Full menu** on |

The other Fn + button combinations are free and do nothing. In a Port or a LÖVE game, only Fn + Start works.

Brightness and volume show up as a thin line on the edge of the screen (brightness on the left, volume on the right) and go away right after the last press.

![The brightness line](images/en/brightness-edge.png)

On the GA36 the panel may break the picture at very high brightness: the top of the line turns amber as a warning. That brightness is still allowed.

## System menu (tap Fn, outside a game)

It opens over any launcher screen. Another tap on Fn, or B, closes it, and the screen below stays as it was.

![System menu](images/en/system-menu.png)

- **Power off**: asks for confirmation.
- **Restart**: asks for confirmation.
- **Settings**: opens the [Settings](en-Settings).

Every Lume confirmation follows the same rule: the action is on top and **Cancel is below, with the focus**. Only ▲ ▼ change the choice, and B goes back without doing anything.

![Power off confirmation](images/en/system-menu-power.png)

## Power button: suspend and power off

- **Tap** (release before 1 s): suspends the console, with the launcher or a game on screen. The game pauses and the screen, light and sound go off. Another tap wakes it at the same point, and the game goes on by itself. Other buttons do not wake it.
- **Hold 2 s**: powers off, saving what is pending.
- **By itself, when idle**: with the launcher idle, the screen dims after 2 min and the console suspends a few minutes later (set it in **Settings → Energy**). Never with a game open.

Before suspending, whatever is pending is written to the card: running out of battery while suspended does not lose the save.

## Charging

Use the console's charging port. On the R36S, charge through the DC port (the OTG port is for the PC and for another console). With **battery protection** on (the default), charging stops at a chosen level to spare the battery; see **Settings → Energy**.

With a game open, whatever it is, when the battery reaches the warning level (10%) **Low battery** shows in the corner for a few seconds, without stopping the game (being tested).

## External controller

A USB or Bluetooth controller with a center button (the Xbox button, Home, PS) uses that button as its own Fn: tap opens the menu, hold shows the hint, center + Start ends the game, and the other shortcuts work the same way. Each connected controller is the next player.
