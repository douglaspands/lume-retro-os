# Sourced by run_tests.sh and measure.sh, inside the builder image: builds for the PC the pinned
# cores of the image with the patches of the project, and the host. Needs REPO, DIST and work.

# build_core <aport with the patches> <name of the tarball> <folder in it> <make arguments>...
# `sub`: where in that folder the sources are (patches and make)
build_core() {
	aport=$REPO/aports/$1
	commit=$(sed -n 's/^_commit="\(.*\)"$/\1/p' "$aport/APKBUILD")
	name=$2-$commit.tar.gz
	src=$work/$3-$commit${sub:+/$sub}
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

build_gamegear() {
	build_megadrive
	gamegear_core=$megadrive_core
}

build_ngp() {
	build_core libretro-mednafen-ngp-lume libretro-mednafen-ngp-lume beetle-ngp-libretro
	ngp_core=$src/mednafen_ngp_libretro.so
	ngpc_core=$ngp_core
}

build_wonderswan() {
	build_core libretro-mednafen-wswan-lume libretro-mednafen-wswan-lume beetle-wswan-libretro
	wonderswan_core=$src/mednafen_wswan_libretro.so
}

# The core and the system folder of the package: C-BIOS and our machines, no proprietary file. The
# ColecoVision has no free BIOS, so its games do not start here.
build_msx() {
	build_core libretro-bluemsx-lume libretro-bluemsx-lume blueMSX-libretro PLATFORM_DEFINES="-O2 -w"
	msx_core=$src/bluemsx_libretro.so
	msx_system=$work/bios
	mkdir -p "$msx_system/Machines/MSX" "$msx_system/Machines/MSX2" "$msx_system/Machines/MSX2+"
	cp -r "$src/system/bluemsx/Databases" "$msx_system/"
	for m in "MSX - C-BIOS" "MSX2 - C-BIOS" "MSX2+ - C-BIOS"; do
		cp -r "$src/system/bluemsx/Machines/$m" "$msx_system/Machines/"
	done
	cp "$aport/machine-msx.ini" "$msx_system/Machines/MSX/config.ini"
	cp "$aport/machine-msx2.ini" "$msx_system/Machines/MSX2/config.ini"
	cp "$aport/machine-msx2p.ini" "$msx_system/Machines/MSX2+/config.ini"
}

# The arcade boards: one core for CPS-1, CPS-2 and Neo Geo
build_fbalpha() {
	sub=svn-current/trunk
	build_core libretro-fbalpha2012-lume libretro-fbalpha2012-lume fbalpha2012 -f makefile.libretro
	sub=
	fbalpha_core=$src/fbalpha2012_libretro.so
}

build_pcengine() {
	build_core libretro-mednafen-pce-fast libretro-mednafen-pce-fast beetle-pce-fast-libretro -f Makefile
	pcengine_core=$src/mednafen_pce_fast_libretro.so
}

# On the PC the core picks the same renderer as on both consoles (gpu_neon)
build_psx() {
	# the builder image has no kernel headers; without this one the core only does not punch holes in files
	mkdir -p "$work/include/linux"
	: > "$work/include/linux/falloc.h"
	export C_INCLUDE_PATH="$work/include"
	build_core libretro-pcsx-rearmed-lume libretro-pcsx-rearmed-lume pcsx_rearmed -f Makefile.libretro
	psx_core=$src/pcsx_rearmed_libretro.so
}

build_host() {	# after build_snes, whose libretro.h it uses
	gcc -std=gnu99 -O2 -g -Wall -Wextra -I"$libretro_h" -o "$work/effects_host" \
		"$REPO/tests/effects/effects_host.c"
}
