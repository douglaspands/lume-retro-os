# Play with another console

> **Being tested.** Playing with another console is done in the system and is still being proved on the consoles. Some screens and messages may change.

Two consoles with Lume, joined by a **USB-C to USB-C cable** on each one's OTG port, play together. For the player there is one way to do it, whatever the emulated console:

- **Game Boy, Game Boy Color and Game Boy Advance**: the cable plays the part of the old link cable. Each console runs **its own** game and **its own** save; they can be different games that talk to each other (trades between versions of the same series, for example). The link starts when the game enters its link mode.
- **The others (NES, Super Nintendo, Mega Drive, PC Engine, PlayStation, arcade, Nintendo 64...)**: both run the **same** game; each console is a player (the host is player 1). The second console's save does not change.

The screens only say "play with another console".

## The steps

1. **Plug the USB-C cable** into the OTG ports of both consoles. The R36S powers the cable; with two R36S, the first one that looks. The GA36 does not power the cable.
2. **Open the game and call the other console**, in one of these ways:
   - in the launcher, in the [game menu](en-Game-menu): **Play with another console** (it shows the other console's model on the right);
   - with the game open, in the [Fn menu](en-Fn-menu-during-a-game): **Call another console** (or **Look for another console**, if the other one has not been found on the cable yet).
3. **The other console gets the invitation** and chooses **Accept**. If it has more than one game that links, it chooses which.
4. **Both keep a copy of the save** and the match starts. During the match the consoles are in performance mode.
5. **To finish**, close the game or unplug the cable: each one goes on alone, with a notice.

On the Game Boy Advance, the link also starts **by itself**: with the game open on both, plugging the cable and entering the game's link mode is enough.

## From the launcher

![Play with another console in the game menu](images/en/link-game-menu.png)

The one who invites sees **Invitation sent**, with Cancel:

![Invitation sent](images/en/link-waiting.png)

The other console sees the invitation over any screen, with the focus on **Decline** (B also declines):

![Invitation received](images/en/link-invite.png)

With more than one game that links, it chooses:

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

## During the match

- The Fn menu **does not pause** the game (the other player goes on) and has no Reset or Load state. Save state still works.
- Load state and the RetroArch menu do not work in a match: the notice "Not in a match" shows.
- If the other console leaves or the cable drops, a notice says so and the game goes on only on your console.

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

## What you need

- Both consoles with the same version of Lume.
- On systems other than the Game Boy, the same game on both, with the same emulator.
- Mega Drive, Master System, SG-1000 and Sega CD, for now, only between two consoles of the same model (two GA36 or two R36S).

If your progress gets spoiled, bring the save back from the [save copies](en-Save-states-and-save-copies).

Without a cable between the consoles, you can play through a PC's cables: see [Play with another console through the PC](en-Play-with-another-console-through-the-PC).
