# Play with another console

> **Being tested.** Playing with another console is done in the system and is still being proved on the consoles. Some screens and messages may change.

Two consoles with Lume, joined by a **USB-C to USB-C cable** on each one's OTG port, play together. For the player there is one way to do it, whatever the emulated console:

- **Game Boy, Game Boy Color and Game Boy Advance**: the cable plays the part of the old link cable. Each console runs **its own** game and **its own** save; they can be different games that talk to each other (trades between versions of the same series, for example). The link starts when the game enters its link mode.
- **The others (NES, Super Nintendo, Mega Drive, PC Engine, arcade, Nintendo 64...)**: both run the **same** game; each console is a player (the host is player 1). The second console's save does not change. Super Nintendo also works between a GA36 and an R36S.

The screens only say "play with another console".

## The steps

1. **Plug the USB-C cable** into the OTG ports of both consoles. The R36S powers the cable; with two R36S, the first one that looks. The GA36 does not power the cable. The R36S also looks for the other console by itself, now and then (being tested).
2. **Open the game and call the other console**, in one of these ways:
   - in the launcher, in the [game menu](en-Game-menu): **Play with another console** (it shows the other console's model on the right);
   - with the game open, in the [Fn menu](en-Fn-menu-during-a-game): **Call another console** (or **Look for another console**, if the other one has not been found on the cable yet).
3. **The other console gets the invitation** and chooses **Accept**. If it has more than one game that links, it chooses which.
4. **Both keep a copy of the save** and the match starts. Every match runs in **performance mode** on both consoles, and the mode goes back to your choice when it ends.
5. **To finish**, close the game or unplug the cable: each one goes on alone, with a notice.

## Game Boy, Game Boy Color and Game Boy Advance: the link is automatic

On these systems nobody has to invite anyone: with the game open on both consoles and the cable plugged in, the match **starts by itself** when **both games enter the link menu** (the game's own link room). No screen shows up and the game does not restart; the "Linked" notice confirms it.

- Some games ask for a link mode. Pick the multi-cartridge one (in some games the option is called **Multipak link**); the single-cartridge mode is in the next section.
- If the link takes a while, the **Look for another console** line of the [Fn menu](en-Fn-menu-during-a-game) looks for the other console on the cable right away.
- Systems other than the Game Boy use the invitation of the steps above.

## The new consoles

> **Being tested.**

| Console | How it links |
|---|---|
| Neo Geo Pocket and Neo Geo Pocket Color | by the handheld's link cable: each one with its own game, and the link starts by itself when the game enters its link menu. A black-and-white one links with a Color one |
| WonderSwan and WonderSwan Color | the same, by the WonderSwan cable |
| MSX, MSX2 and ColecoVision | by invitation, both with the same game; the game reopens for the match and each plays with its own pad (and its own [button map](en-Fn-menu-during-a-game)) |

On the MSX and ColecoVision, both consoles also need the same BIOS files (or neither of them) and the same emulator options; otherwise **The BIOS files differ** or **The options differ** shows. The Tamagotchi does not link with another console.

## An invitation over an open game

The invitation arrives even if the other console is in the middle of a game, whichever it is. Its game pauses and the question shows over it:

![Invitation over a game](images/en/ingame-link-invited.png)

**Decline** (with the focus; B too) goes on with the game. **Accept** closes that game, as from the menu, and opens the game of the invitation. With no game that links, **No game for this match** shows.

## From the launcher

In the [game menu](en-Game-menu), **Play with another console** shows even before the other console is found: Lume then looks on the cable for up to 25 seconds and invites by itself when the other one answers. On the GA36, look on the other console too, because the GA36 does not power the cable.

![Play with another console in the game menu](images/en/link-game-menu.png)

The one who invites sees **Invitation sent**, with Cancel:

![Invitation sent](images/en/link-waiting.png)

The other console sees the invitation over any screen, with the focus on **Decline** (B also declines):

![Invitation received](images/en/link-invite.png)

If it has a game with the same name, **Accept** goes straight into it. Only when it has none, it chooses among the games that link:

![With which game](images/en/link-pick.png)

If the other does not accept, **Invite again** or **Back**:

![Invitation not accepted](images/en/link-refused.png)

## With the game open, from the Fn menu

With another console on the cable, the Fn menu has **Call another console**, with its model:

![Call another console](images/en/ingame-call.png)

![Waiting for the answer](images/en/ingame-call-wait.png)

Without another console found, the line is **Look for another console**: the console looks on the cable for up to 20 seconds.

![Look for another console](images/en/ingame-find.png)

![Looking on the cable](images/en/ingame-find-wait.png)

Once accepted, a notice confirms it and the game goes on (on some systems the game reopens at the same point):

![Linked](images/en/ingame-link-on.png)

## Joining without the game (Game Boy Advance, single cartridge)

Some Game Boy Advance games have a **single-cartridge** mode: one console has the game and the other receives the program over the cable, like a GBA with no cartridge. Here the second console **does not need to have the game**.

1. On the console that **has** the game: game menu, **Play with another console** (or **Call another console**, in the Fn menu).
2. On the other console: **Accept** and, at the question, **Join without the game** (if it has other GBA games, the option is in the list, before Decline).
3. On the console that has the game, once it opens, enter the game's single-cartridge mode and start the transfer.
4. Wait: the game comes over the cable in about **2 minutes**, and then both play.

![Join without the game?](images/en/link-no-game.png)

- The console without the game needs the file **`gba_bios.bin`** in the `bios` folder of its card (only that one). Without the BIOS nothing opens: the notice **The GBA BIOS is missing** shows and the console that invited sees the refusal.
- Both consoles stay in performance mode from the moment the game opens, because the transfer is long.
- The console without the game keeps nothing on its card: the program it received goes away when the game closes.

![The GBA BIOS is missing](images/en/link-no-bios.png)

## During the match

- The Fn menu **does not pause** the game (the other player goes on) and has no Reset or Load state. Save state still works.
- Load state and the RetroArch menu do not work in a match: the notice "Not in a match" shows.
- If the other console leaves or the cable drops, a notice says so and the game goes on only on your console, **at normal speed** (the match's performance mode ends with it).

![Menu in a match](images/en/ingame-link-menu.png)

![The other console disconnected](images/en/ingame-link-lost.png)

## Messages you may see

| Message | What to do |
|---|---|
| **The … is in another game** | invite again when the other player is back in the menu |
| **These games do not link** | the other console has no game that links with this one |
| **Card full** | free some space: the match does not open without the copy of the save |
| **The … needs an update** | both consoles need the same version of Lume |
| **The cable has no power** | move the USB adapter to the other console, or plug in a powered hub |
| **The GBA BIOS is missing** | copy `gba_bios.bin` to the `bios` folder of the card of the console that joins without the game |

## What you need

- Both consoles with the same version of Lume.
- On systems other than the Game Boy, the same game on both, with the same emulator.
- Sega CD and PlayStation matches are **paused**: the console that hosts does not reach full speed yet, so the option does not show for those games.
- A LÖVE game with a network match uses the same invitation.
- If you set a game to an emulator that cannot play a match, the match uses the system's emulator; playing alone keeps your choice.

If your progress gets spoiled, bring the save back from the [save copies](en-Save-states-and-save-copies).

Without a cable between the consoles, you can play through a PC's cables: see [Play with another console through the PC](en-Play-with-another-console-through-the-PC).
