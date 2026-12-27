# Boot and choosing the screen (DTB)

## What happens at power on

1. The console's factory bootloader loads Lume (the screen may stay black for a second or two).
2. The **Lume logo with a progress bar** appears: starting the system, mounting the card, starting services, opening the launcher.
3. The Dock opens: in about **8 seconds on the GA36 and 10 on the R36S**, counted from the start of the system.

![Logo and progress bar](images/en/boot-splash.png)

- **R2 shows the boot text.** Below the logo there is the hint "R2 console": pressing R2 at any moment replaces the logo with the system text (the log), from the start. The next boot shows the logo again.
- **A failure shows by itself.** If a step fails, the boot text appears without R2, with the error line.

![The boot text (R2)](images/en/boot-console.png)

- **First boot and long tasks.** Sometimes the boot runs a task before opening the games (checking the card, optimizing the card, refreshing the lists, receiving an update). It has its own screen with the step and the bar. Do not power off then.

![A long task at boot](images/en/task-card-check.png)

## Choosing the screen (device tree, DTB)

The device tree (DTB) tells the system what your device's hardware is: screen, buttons, sound and battery. There are many variants of the R36S and its clones, and each may need a different DTB.

**Usually there is nothing to do.** Lume checks the screen at power on and:

- uses the DTB that recognizes the panel (the R36S "V5" is recognized this way);
- uses what it already learned on this device;
- if the screen does not answer (black screen), tries the console's other DTBs, one per boot, and learns the first one that works.

The GA36 has two screens (panel 1, the factory one, and panel 2), and nothing tells them apart by itself: if the picture on your GA36 looks wrong, choose the other panel from the list.

### Choose from the list, with the buttons

1. With the console off, **hold Vol −** and power on.
2. **Keep holding Vol −** until the list appears (about 3 seconds after power on; releasing earlier does not open the list).
3. The list shows the console's DTBs, the ones converted from other models (marked "converted") and **Automatic**. The marks mean: `(auto)` would be chosen by itself, `(ok)` already worked on this device, `(forced)` is forced from the PC.
4. **▲ ▼** (or Vol + / Vol −) move; on the R36S, **◀ / L1** and **▶ / R1** jump a page.
5. **A** chooses.

The choice is kept on the card, per device, and holds for the next boots. Without any key for 60 s, the boot goes on with the automatic choice.

> **GA36: do not power on holding Vol +.** That puts the GA36 in a factory USB mode, with no screen, until it is powered off.

### The question "If you can read this, press A to keep it."

On the first boot with a DTB that is new for the device, the screen asks whether you can read the text, with a 15 s countdown:

- **A**: keeps the DTB, and it becomes this device's.
- **No answer** (black screen or nobody there): the console goes back to the previous DTB by itself and no longer uses this one on this device.

The R36S switches DTB by restarting the system from inside, a few seconds more. The GA36 writes its boot image with the chosen panel and restarts once.

### Undo the choice

- **From the list:** choose **Automatic** (the last line). The saved choice is erased and the automatic one is back.
- **From the PC:** in the card's `ROMS/system/etc/` folder, delete your device's `dtb-<soc>-<number>.conf` file (`dtb-rk3326-…` on the R36S, `dtb-a33…` on the GA36). To forget what was learned too, delete `dtb-<soc>-learned.conf`.

### Black screen: force the DTB from the PC

If the screen stays black and you know which DTB fits:

1. Put the card in the PC.
2. On the **BOOT** partition, in the `dtbs` folder, create the text file `force` with the DTB name on one line: for example `ga36-panel2` (GA36 with panel 2) or `r36s-v5` (R36S V5). The names are those of the files in `BOOT/dtbs/a33/` (GA36) and `BOOT/dtbs/rk3326/` (R36S, and the converted ones in `BOOT/dtbs/rk3326/vendor/`), without `.dtb`.
3. Put the card back and power on.

`force` holds while the file exists. **Delete `BOOT/dtbs/force`** to go back to the automatic choice. A name that does not exist is ignored. If the forced DTB hangs before the question, power off and on: the next boot goes back to the last one that worked.

The DTBs converted from other models are **compatible by conversion, without a guarantee**: only the R36S V5 has been proved.

## Where the logs are

On the card's `ROMS` partition (it opens on any PC, or over the PC cable):

- `ROMS/logs/boot/boot-<n>.log`: the log of each boot. The `lume-bootsel:` lines tell which DTB was used and why (`selected <name> (reason: …)`).
- `ROMS/logs/events.log`: a summary, with the line `boot OK device tree selected …`.

The logs are always in English.
