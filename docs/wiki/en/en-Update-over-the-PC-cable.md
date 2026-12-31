# Update over the PC cable

A new version of Lume goes to the console over the USB cable, without taking the card out. Games, saves and settings stay.

## What you need

- A PC with Linux and the Lume project, with [`uv`](https://docs.astral.sh/uv/), and a built version (see [Development](en-Development)).
- A USB cable on the console's **OTG** port (not the charging one), with no adapter.
- Battery above 20%.
- In **Settings → USB**, **PC access by cable** on (the default).

## The steps

1. Turn the console on and plug the cable. On the PC it shows as "Lume GA36" or "Lume R36S".
2. In the project folder, run:

   ```sh
   uv run lume push
   ```

3. The command reads the console (version, model, battery, space), shows what will change and asks for confirmation.
4. It sends only the files that changed, checks each one **on the console** and, if any arrives different, changes nothing.
5. The console shows the update screen and restarts with the new version. The command waits for the console to come back and checks the boot.

![Receiving an update](images/en/task-update.png)

If the cable drops or the power runs out in the middle, the next `lume push` sends everything again, and the console keeps starting with the previous version. If nothing else works, the card can be rewritten from the PC with `lume flash console /dev/sdX --update`, which keeps the games.

`lume push --build <version>` sends a specific version; `lume push` alone goes back to the latest.

## Files over the cable

With the same cable, the PC also sees the console's games partition:

- **In the file manager** (MTP): the console shows as a device, with `ROMS` (games, BIOS, saves, pictures, logs). Copy games to `roms/<system>/` and use **Settings → Games → Refresh lists**.
  With card 2 in the console, it shows next to it as `ROMS SD2`, also when it goes in with the cable already plugged. On card 2 a file gets its name only after it is copied whole. During a copy, the safe removal of the card is refused: wait for the copy to end. After copying, use **Refresh lists** or unplug the cable.
- **Over the cable network** (for terminal users): `sftp://root@<address>/storage` in the file manager, or `scp` and `rsync`. The address is in **Settings → USB**.
