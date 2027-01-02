# Effects the games counted on

> **Being tested.** The effects are in the system and are still being proved on the consoles (only the Game Boy Advance one was already in use). Anything that turns out heavy or odd may change its default.

Many games counted on the screens of their time to form the picture: the slow screen of the handhelds, the phosphor of the tube TV, one dot on and one dot off that the TV cable joined, a sprite drawn on every other frame to look transparent. On a modern screen this turns into something flickering or striped. Lume gives back the effect the game expected, **on by default**, and leaves the rest of the picture sharp. Scanlines, LCD grid and curved screen are not part of it.

## Smoothing is a different thing

The **Smoothing** line of the [game menu](en-Game-menu) (Off or Soft) only changes how the scaled picture looks: it is your taste. The effects on this page are part of the game and stay on whatever Smoothing says.

## What each console has

| Console | What the effect gives back | Emulator option | To turn it off |
|---|---|---|---|
| NES | sprites that take turns or flicker to look transparent stay steady, with no trail | Steady Sprites | disabled |
| Mega Drive, Sega CD | shadows, water and glass drawn with alternating dots | Join Dithering (TV Transparency) | disabled |
| Sega 32X | the same | Join Dithering (TV Transparency) | disabled |
| Game Gear | the slow screen of the handheld | LCD Ghosting Filter | disabled |
| Game Boy, Game Boy Color | the slow screen of the handheld | Interframe Blending | disabled |
| Game Boy Advance | the slow screen of the handheld | Interframe Blending | disabled |
| Neo Geo Pocket, Neo Geo Pocket Color | the slow screen of the handheld | LCD Ghosting | disabled |
| WonderSwan, WonderSwan Color | the slow screen of the handheld | LCD Ghosting | disabled |
| MSX, MSX2, ColecoVision | the phosphor of the tube TV | TV Persistence | disabled |
| Atari 2600 | objects the game shows by turns because the console could not draw them all at once | Phosphor mode | off |
| Neo Geo, CPS-2 | transparent shadows and signs, drawn on every other frame | Join what is drawn on every other frame… | disabled |

The option names are the ones the emulator brings; some exist only in English.

What an effect does not solve: on the NES, an object that changes its drawing while it flickers keeps flickering. What blinks slowly on purpose (a character that was hit, for example) generally keeps blinking.

## Turning an effect off

1. Turn on **Settings → Games → Full menu**, open the game and press **Fn + B** (RetroArch menu).
2. In the Quick Menu, open **Core Options**.
3. Change the option in the table.

The choice belongs to the emulator: it holds for every game it opens.

## Game Boy and Game Boy Color: less flicker

From the start, the **Interframe Blending** option is at **LCD Ghosting (Accurate)**, which imitates the screen of the handheld. What a game draws on every other frame to look transparent still flickers a little: about a third of the strength. For no flicker there at all, change the option to **Simple**.

## Steady transparency

On the Game Gear, Neo Geo Pocket and WonderSwan, the option starts at **steady** (Steady Transparency): it joins what a game shows on every other frame, and also what shows for two frames and hides for two. Two things to know: a character that blinks after being hit also turns half transparent, and a figure that changes its pose every two frames can show the old pose over the new one.

The same choice is in the launcher, in the options of the console and of the game, on the row **Screen type**: **Steady blend**, **Less trail** (half of the frame before, the default until now) or **More trail** (the delay of the Game Boy Color, where what is drawn on every other frame still flickers a little).

On the MSX and ColecoVision, **steady** is there to choose and is not on by default.
