# Settings

Open them from the gear icon at the end of the Dock, or from the **system menu** (tap Fn → Settings).

The list is on the left; on the right, the panel of the focused item shows the value or what the item does. In the list, ▲ ▼ choose the item and **A** or ▶ enter its panel; in the panel, ▲ ▼ change the line, ◀ ▶ change the value, **A** runs and **B** goes back to the list. **B** in the list goes back to the screen the Settings were opened from.

Power off, Restart and Suspend are not here: they are in the [system menu](en-Getting-started-and-buttons) and on the power button.

## Wi-Fi

Wi-Fi needs a USB Wi-Fi adapter on the OTG port; without it, the panel says "No Wi-Fi adapter" and comes up by itself when you plug one in.

![Wi-Fi](images/en/settings-wifi.png)

- **Wi-Fi**: on and off.
- **Connected**: the current network, with signal and address.
- **Saved networks** and **Nearby networks**: **A** on a network connects (asks for the password on a secured one), disconnects or forgets.
- **Add a network**: with the **Router WPS button** (press the router's button; Lume waits up to 2 min) or with a **File on the card**.
- **Forget all networks**: erases the saved passwords.

The password is typed with the on-screen keyboard; a USB or Bluetooth keyboard types too.

![Password keyboard](images/en/settings-wifi-keyboard.png)

**From the card, without typing:** on a PC, create a `.txt` file in the `ROMS/system/network/` folder with two lines, `name = NetworkName` and `password = thepassword`. Lume reads the file when the panel opens and when Wi-Fi turns on, saves the network, connects and deletes the file.

![Add from the card](images/en/settings-wifi-card.png)

**SSH over Wi-Fi** (for terminal users, off by default): in the Wi-Fi panel; on, it shows the command and a code to log in to the console from a PC on the same network.

## Bluetooth

Also needs a USB adapter. Made for headphones and controllers.

![Bluetooth](images/en/settings-bluetooth.png)

- **Bluetooth**: on and off. When turned on, it reconnects the last headphones and the controllers by itself.
- **Pair headphones** / **Pair controller**: put the device in pairing mode (usually, hold its button until the light blinks) and Lume pairs the first one it finds, with no list to pick from.
- **Paired**: **A** connects, disconnects or forgets.
- **Search for devices**: the search lasts 15 s, headphones first; **A** on a found device pairs it.
- **Forget all devices**: starts over.

![Devices found](images/en/settings-bluetooth-found.png)

With headphones connected, the sound goes to them. A connected controller becomes the next player. Pairings are kept on the card.

## Language

Português (Brasil), English or Español. It holds for the launcher, for RetroArch and for the system messages on screen.

![Language](images/en/settings-language.png)

## Theme

**Lume** (the default), **Lume Brands** (each console in its brand color, with the logos you put in `ROMS/system/lume/themes/lume-marcas/icons/<system>.color.png`), **Dark** and **Light**.

![Theme](images/en/settings-theme.png)

## Display

- **Light mode**: no animations or transparency.
- **Show clock**: shows the time at the top. The clock only appears after the time is set.

![Display](images/en/settings-display.png)

## Set the time

Set the console's date and time here. Until the time is set, the clock does not show.

![Set the time](images/en/settings-time.png)

**A** opens the date and time fields: **▲ ▼** change the value, **◀ ▶** switch field, **L1 / R1** jump. **A** asks for confirmation ("Set time" on top, Cancel with the focus).

![Changing the time](images/en/settings-time-set.png)

## Volume

◀ ▶ adjust. The volume buttons do the same on any screen.

![Volume](images/en/settings-volume.png)

## Brightness

◀ ▶ adjust (Fn + Volume does the same on any screen). **Restart learning** erases the brightness limit this device learned. On the GA36, the top range shows in amber: there the panel may break the picture.

![Brightness](images/en/settings-brightness.png)

## Energy

![Energy](images/en/settings-energy.png)

| Line | What it does |
|---|---|
| **Battery protection** | on (the default), charging stops at the chosen level while the console is on, and a little before full while it is off; off, it charges to 100% |
| **Stop charging at** | the level where charging stops |
| **Power off at critical battery** | on, it powers off by itself with the battery nearly empty |
| **Overclock** | more performance in games (the factory clocks), more heat and less battery; off by default. Each game can have its own in the [game menu](en-Game-menu) |
| **Performance mode** | processor always at full speed in games: more heat and much less battery |
| **Suspend when idle** | suspends by itself with the launcher idle (never in a game or with the PC cable) |
| **Suspend after** | 5, 10, 15 or 30 min |

![Suspend when idle](images/en/settings-energy-idle.png)

## System

Model, CPU (clock and temperature), memory, the launcher's own memory and the card space. Values only.

![System](images/en/settings-system.png)

## About

The system, the version (the build), the model, the kernel, the versions of the main libraries (SDL, Mesa, RetroArch, Alpine) and of the ports base. **All packages** opens the list of every installed package (▲ ▼, L1 / R1 by 10, B goes back).

![About](images/en/settings-about.png)

![All packages](images/en/settings-about-packages.png)

## Card

![Card](images/en/settings-card.png)

- **Free space** on the games partition.
- **Last optimization** and **Last check**: the boot when they happened and how much was freed.
- **Optimize now**: the console restarts, optimizes the card and repairs the system partition before opening the games. Asks for confirmation.

![Optimize now](images/en/settings-card-optimize.png)

- **Expand to the end of the card**: shows when there is unused space after the games partition (for example, after moving Lume to a bigger card). The console restarts and the games partition grows to the end; games and saves stay as they are.

![Expand](images/en/settings-card-expand.png)

![Expand confirmation](images/en/settings-card-expand-confirm.png)

### Card 2 (slot 2)

With an exFAT or FAT32 card in **slot 2**, the games in its `roms/<console>/` join the same list, and the panel shows card 2:

- **Free on card 2**: its free space.
- **Remove card 2 safely**: writes what is left and releases the card. **Take it out only when "You can take card 2 out" shows.** With a game open, a copy running or the PC using the card, it stays in use and the notice says why. If a write failed, the notice asks you to **save again** in the game before removing it. Turning the console off releases it too.
- **Use card 2 again**: for a card released and not taken out.
- When the card cannot be used, the "Card 2" line says why ("Format not supported", "Wrong size", "Damaged", "Repeated identifier", "Read only", "Read error", "Full"...) and the note at the foot says what to do. Nothing is erased unless you ask. On a full card, free at least 100 MB on a PC.

**Notices.** When a card goes in, the console says how many games joined the list. A card taken out without removing it is said; if one of its games was open, the game closes and **the last save written on the card is the one that counts**.

**Faulty card.** After each game of card 2, the console checks that the card still writes and reads. If it does not, its games leave the list and the notice says that the **last save may not have been written**. If the card fails only for a moment while saving, the game goes on and a notice asks you to **save again**. With a card that has already given one of these notices, copy the saves somewhere else and replace the card.

**Repair.** A card taken out without removing it is checked when it comes back. If the repair takes or changes save or state files, the notice says how many and where the copy made before is, in the `recovery/` folder of card 1, or that there is none. Only you delete that copy.

### Format card 2

- **Format card 2**: leaves the card in **slot 2** empty and ready for games, in exFAT. It also works on a card the console could not read. It **erases everything** on it, and nothing can be recovered. The question says how many games and saves are on the card ("Format and erase everything" on top, Cancel with the focus). At the end the card is already in use, with the folders `roms/`, `bios/`, `saves/` and `states/`.
- A card formatted this way **does not start the console**: for that, use "Install on card 2".
- If the format stops in the middle, the card may not be readable until it is formatted again. Nothing changes on the system card.

### Install on card 2

- **Install on card 2**: shows with a card in **slot 2**, in use or not (but not with a repeated identifier). It **erases everything** on card 2 and installs Lume for both consoles on it, with an empty games partition up to its end. Nothing of the system card's games, saves or settings goes along. It asks for confirmation ("Format and install" on top, Cancel with the focus) and shows the progress. At the end, card 2 boots from slot 1 of the GA36 and of the R36S.

![Install on card 2](images/en/settings-card2.png)

![Card 2 confirmation](images/en/settings-card2-confirm.png)

![Progress](images/en/task-card2.png)

![Card 2 ready](images/en/settings-card2-ok.png)

If something goes wrong ("Card 2 is too small", "Card 2 is in use", "Could not write to card 2"...), nothing changes on the system card.

## USB

- **PC access by cable**: on (the default), a PC on the USB cable sees the files and can log in to this console. Off, the cable only serves to play with another console. It changes at once, without confirmation.
- **Address**: the console's address on the cable network.

![USB](images/en/settings-usb.png)

To turn it back on without the screen: put the card in a PC and delete the line `usb_ssh = false` from `ROMS/system/lume/settings.toml`.

## Games

- **Refresh lists**: reads the game folders again (after copying games over the cable, for example).
- **Full menu**: off, the RetroArch menu is hidden during a game. Turning it on asks for confirmation and warns that a wrong change in RetroArch affects every game; it holds from the next game and unlocks **Open RetroArch** (the RetroArch menu without a game) and RetroArch's notifications.

![Games](images/en/settings-games.png)

![Turn on the full menu](images/en/settings-games-full-menu.png)

## Factory settings

To bring everything back to factory settings, delete the card's `ROMS/system/` folder from a PC. Games and saves stay.
