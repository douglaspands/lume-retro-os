# The seed of the kernel's random number generator (fast-boot 2.2, D3), shared by the init and
# the tests.
#
# Neither console has random numbers ready early in the boot (the GA36 only at about 8 s), and a
# program that asks for them stops until they are. The seed kept on the card makes the generator
# ready as soon as it is credited (256 bits, _credit_init_bits of drivers/char/random.c).
#
# The work is done by OpenRC's seedrng, from the system root: it deletes the seed and syncs the
# folder before it credits it, so a seed never counts in two boots, and then leaves a new one.
# It never waits for random numbers. The new seed only counts (seed.credit) when the generator
# was ready; without a seed to start from it is a seed.no-credit, and bootlog saves the first
# good one later in the boot, after the launcher's first frame.
#
# One folder per card, named by the card's own id: the copy of a card on another card starts
# without a seed, instead of with the one the first card also has.
#
# Nothing waits for it: it runs in the background, next to the rest of the init, and goes on
# after the switch_root. What it needs of the initramfs is taken before that (the programs
# started, the kernel log open); in the root it uses only its libraries and /dev/urandom.
# Whoever asks for random numbers before the seed is in waits as without a seed, no more.
#
# One line in the kernel log, never with "ERROR": a boot without a seed is a normal boot, and the
# splash shows the console on an ERROR line.

SEED_PROG=/usr/libexec/rc/sbin/seedrng
SEED_DIR=system/random               # on ROMS; the same in bootlog of lume-core
SEED_LIMIT=${SEED_LIMIT:-10}         # seconds until a stuck seedrng is killed
SEED_BLOCK=${SEED_BLOCK:-/sys/class/block}
SEED_KMSG=${SEED_KMSG:-/dev/kmsg}

# Folder name for the card of partition $1 (/dev/mmcblk0p2): its CID, or "card" without one (vm)
seed_card() {
	local id=""
	read -r id 2>/dev/null < "$SEED_BLOCK/${1##*/}/../device/cid"
	case "$id" in ""|*[!0-9a-fA-F]*) id=card ;; esac
	echo "$id"
}

# The log line for the exit code $1 and the output $2 of seedrng. Only the shell: by now the
# programs of the initramfs may be gone.
seed_result() {
	local l bits="" new="" why=""
	case "$1" in 137|143) echo "random seed: not used: seedrng stopped after ${SEED_LIMIT}s"; return ;; esac
	while read -r l; do
		case "$l" in
		*"Seeding "*" bits and crediting"*) bits=${l#*Seeding }; bits=${bits%% *} ;;
		*"Saving "*" non-creditable seed"*) new="the new one does not count yet" ;;
		*"Saving "*" creditable seed"*) new="new one saved" ;;
		*"Unable to determine pool size"*) ;;       # no /proc in the root yet: 256 bits, the same
		*?*) [ -n "$why" ] || why=${l#"* "} ;;
		esac
	done <<EOF
$2
EOF
	if [ "$1" != 0 ]; then
		echo "random seed: failed (code $1): ${why:-no message}${bits:+; $bits bits read}"
	elif [ -n "$bits" ]; then
		echo "random seed: $bits bits credited, ${new:-no new one}"
	else
		echo "random seed: none on this card, ${new:-no new one}"
	fi
}

# seed_start <root> <partition of ROMS>: with ROMS already on <root>/storage. Returns at once.
seed_start() {
	local root="$1" dir kmsg="$SEED_KMSG"
	[ -w "$kmsg" ] || kmsg=/dev/null
	if [ ! -x "$root$SEED_PROG" ]; then
		echo "<5>lume: random seed: not used: no seedrng in the root" > "$kmsg"
		return 0
	fi
	dir="/storage/$SEED_DIR/$(seed_card "$2")"
	# the /dev of the root is still empty: the real one takes its place at the end of the init
	[ -e "$root/dev/urandom" ] || mknod -m 666 "$root/dev/urandom" c 1 9 2>/dev/null
	(
		# seedrng makes only the last folder
		[ -d "$root${dir%/*}" ] || mkdir -p "$root${dir%/*}" 2>/dev/null
		rc=0
		out=$(timeout -s KILL "$SEED_LIMIT" chroot "$root" "$SEED_PROG" --seed-dir "$dir" 2>&1) || rc=$?
		echo "<5>lume: $(seed_result "$rc" "$out")" >&3
	) 3>"$kmsg" </dev/null &
	return 0
}
