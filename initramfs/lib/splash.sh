# The boot splash (launcher-adjustments 11.2, D9, P-12), shared by the init and the tests.
#
# The kernel of the consoles no longer writes on the panel (no console=tty1 on its command
# line, board/<console>/kernel.config): /dev/console is the serial. lume-splash draws the
# splash on the framebuffer, holds tty1 in graphics mode and writes there the kernel lines the
# console printed before; on R2 or a failure tty1 goes back to text and shows them (see
# aports/lume-bootsel/lume-splash.c). Both functions are cheap: one read of /proc/cmdline and,
# for splash_start, one process in the background; no line in the kernel log, so the boot log
# is the same with and without the splash.
#
# With the panel as a kernel console (the vm, an old command line) nothing changes: the text
# boot of before.

SPLASH_BIN=${SPLASH_BIN:-/bin/lume-splash}
SPLASH_CMDLINE=${SPLASH_CMDLINE:-/proc/cmdline}
SPLASH_TTY=${SPLASH_TTY:-/dev/tty1}

# panel_is_console: the kernel writes on the panel itself (console=ttyN)
panel_is_console() {
	local c=""
	read -r c 2>/dev/null < "$SPLASH_CMDLINE"
	case " $c " in *" console=tty"[0-9]*) return 0 ;; esac
	return 1
}

# splash_start: the splash in the background; without the program, the kernel lines so far on
# the panel (the text boot, as before; OpenRC writes there through rc-tee)
splash_start() {
	panel_is_console && return 0
	if [ -x "$SPLASH_BIN" ]; then
		"$SPLASH_BIN" </dev/null >/dev/null &
		return 0
	fi
	dmesg > "$SPLASH_TTY" 2>/dev/null
	return 0
}

# splash_shell: the emergency shell on the panel too, where it was before (the init then opens
# the one on /dev/console, the serial). The splash shows the console by itself when it reads
# "opening emergency shell". Needs `setsid -c` (busybox); without it, only the serial shell.
splash_shell() {
	panel_is_console && return 0
	[ -c "$SPLASH_TTY" ] || return 0
	printf '\033[?25h' > "$SPLASH_TTY" 2>/dev/null
	setsid -c sh <"$SPLASH_TTY" >"$SPLASH_TTY" 2>&1 &
	return 0
}
