# Sourced by run_tests.sh and measure.sh, inside the builder image: builds for the PC the pinned
# cores of the image with the patches of the project, and the host. Needs REPO, DIST and work.

# build_core <aport with the patches> <name of the tarball> <folder in it> <make arguments>...
build_core() {
	aport=$REPO/aports/$1
	commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$aport/APKBUILD")
	name=$2-$commit.tar.gz
	src=$work/$3-$commit
	shift 3
	cp "$DIST/$name" "$work/$name"
	(cd "$work" && grep "  $name\$" "$aport/APKBUILD" | sha512sum -c - >/dev/null)
	tar -xzf "$work/$name" -C "$work"
	for p in "$aport"/*.patch; do
		[ ! -f "$p" ] || patch -s -F0 -d "$src" -p1 < "$p"
	done
	case "$aport" in
	*snes9x2005*)
		# Only for the measurement: tell which video modes the game asked for. The core draws the
		# "pseudo 512" as a mix at 256 columns, so the width of the picture does not show it.
		sed -i 's/^   GFX.Pseudo = Memory.FillRAM \[0x2133\] & 8;$/&\n   if (!PPU.ForcedBlanking) lume_probe |= (GFX.Pseudo ? 1 : 0) | (PPU.BGMode == 5 || PPU.BGMode == 6 ? 2 : 0) | (IPPU.Interlace ? 4 : 0);/
			s/^void S9xUpdateScreen(void)$/static unsigned lume_probe;\nunsigned retro_lume_probe(void) { unsigned bits = lume_probe; lume_probe = 0; return bits; }\n&/' \
			"$src/source/gfx.c"
		grep -q 'lume_probe |=' "$src/source/gfx.c"
		;;
	esac
	make -C "$src" platform=unix GIT_VERSION=test -j4 "$@" > "$work/build.log" 2>&1 ||
		{ tail -n 40 "$work/build.log"; exit 1; }
}

build_snes() {
	build_core libretro-snes9x2005-plus-lume libretro-snes9x2005-plus-lume snes9x2005 \
		-f Makefile USE_BLARGG_APU=1
	snes_core=$src/snes9x2005_plus_libretro.so
	libretro_h=$src/libretro-common/include
}

build_nes() {
	build_core libretro-fceumm-lume libretro-fceumm-lume libretro-fceumm -f Makefile.libretro
	nes_core=$src/fceumm_libretro.so
}

build_megadrive() {
	build_core libretro-genesis-plus-gx-lume libretro-genesis-plus-gx-lume Genesis-Plus-GX \
		-f Makefile.libretro
	megadrive_core=$src/genesis_plus_gx_libretro.so
}

build_host() {	# after build_snes, whose libretro.h it uses
	gcc -std=gnu99 -O2 -g -Wall -Wextra -I"$libretro_h" -o "$work/effects_host" \
		"$REPO/tests/effects/effects_host.c"
}
