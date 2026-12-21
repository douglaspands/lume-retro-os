# Play with another console through the PC

> **The normal way is the direct USB-C cable between the consoles** ([Play with another console](en-Play-with-another-console)). The way through the PC is for when you do not have that cable, or want to try a match with both consoles already on the PC. It is **being tested**, like playing with another console.

## What it is

Each console is plugged into the PC with its own USB cable, on the OTG port. The PC **relays** the link between the two: one console hosts (the center) and the other comes in through the PC.

```
 R36S --USB cable-- PC --USB cable-- GA36
 center             relays           the other
```

## What you need

- A PC with Linux and the Lume project downloaded, with [`uv`](https://docs.astral.sh/uv/) installed (see [Development](en-Development); there is no need to build the image).
- Two USB cables, one per console, on the **OTG** ports (no adapter).
- On each console, **Settings → USB → PC access by cable** on.
- The same game on both (or, on the Game Boy, games that link), with the same file name or a part of it in common.

## The steps

1. Turn on both consoles and plug each one into the PC.
2. In the project folder, run, replacing `<system>` with the emulated console (`gba`, `snes`, `megadrive`, `psx`...) and `<text>` with a part of the game's file name:

   ```sh
   uv run python tests/device/link_match.py --system <system> --game <text> --keep-open
   ```

   The command opens the game on both consoles, starts the relay on the PC, checks that the link is up and leaves the match open for you to play. It keeps the save and the settings before and puts them back at the end.
3. Play. To finish, close the game on the consoles and press Ctrl+C on the PC.

To choose the host, add `--center r36s` or `--center ga36`.

### Only the relay

If you already know how to open the match by hand, run only the relay:

```sh
uv run lume link-proxy --center r36s
```

It shows each connection, with its duration and bytes. Open the match on the center as the server; on the other console, connect to the PC's address on its cable network (the command shows it).

## Limits

- **More delay than the direct cable**: the round trip through the PC is about **3.5 ms**, against **1.7 ms** on the direct USB-C cable. Most games do not show it, but the direct cable is better.
- The PC has to stay on during the match, with both cables.
- With PC access by cable off on a console, choose the center by its address instead of the model.
