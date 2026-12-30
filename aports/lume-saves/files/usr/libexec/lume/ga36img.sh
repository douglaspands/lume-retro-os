# The boot image of the GA36 (sector 172032), made from the files of BOOT (second-card D24). Sourced by card2.
#
# The vendor U-Boot of the GA36 starts neither from BOOT nor from a set of slots: it loads this image, whose
# kernel must be the ga36/zImage of the same card (its modules are in the slots of ga36/). A push on the R36S
# updates ga36/ and not this sector, so the sector of a system card is no source: the image is made again.
# Android boot image v0, byte for byte as src/lume_tool/bootimg.py and lume-bootsel (make_bootimg) make it.

GA36_PANEL1=sun8i-a33-ga36-mb-v1.2-panel1.dtb   # what the build puts there; the first start of the GA36
                                                # changes the panel by itself (boot-dtb-select D16)
GA36_MAX=65536                                  # sectors of the "boot" partition of the vendor table

le32() { set -- $(dd if="$1" bs=1 skip="$2" count=4 2>/dev/null | hexdump -v -e '/1 "%u "'); [ $# = 4 ] && echo $(( $1 + $2 * 256 + $3 * 65536 + $4 * 16777216 )); }
le32_bytes() {
	printf "\\$(printf %03o $(($1 & 255)))\\$(printf %03o $(($1 >> 8 & 255)))\\$(printf %03o $(($1 >> 16 & 255)))\\$(printf %03o $(($1 >> 24 & 255)))"
}
zeros() { dd if=/dev/zero bs="$1" count=1 2>/dev/null; }

# ga36_dtb <disk> <sector> <boot> <work file>: the device tree for the image, on stdout: the one the image in
# the disk carries, when BOOT still has it (a console with another panel), else that of panel 1. 1: BOOT has none
ga36_dtb() {
	local at=$(($2 * 512 + 2048)) kn zs ze dn f
	kn=$(le32 "$1" $(($2 * 512 + 8)))
	# a zImage tells its own size: start and end, at 0x28 and 0x2c
	zs=$(le32 "$1" $((at + 40))) ze=$(le32 "$1" $((at + 44)))
	if [ "$(dd if="$1" bs=512 skip="$2" count=1 2>/dev/null | head -c 8)" = 'ANDROID!' ] && [ -n "$kn$zs$ze" ]; then
		dn=$((kn - ze + zs))
		if [ "$ze" -gt "$zs" ] && [ "$dn" -gt 0 ] && [ "$dn" -le 1048576 ] && [ "$kn" -le $((GA36_MAX * 512)) ]; then
			at=$((at + ze - zs))
			dd if="$1" bs=512 skip=$((at / 512)) count=$(((at % 512 + dn + 511) / 512)) 2>/dev/null |
				tail -c +$((at % 512 + 1)) | head -c "$dn" > "$4"
			for f in "$3"/dtbs/a33/*.dtb; do
				[ -f "$f" ] && cmp -s "$f" "$4" && { rm -f "$4"; echo "$f"; return 0; }
			done
			rm -f "$4"
		fi
	fi
	[ -s "$3/dtbs/a33/$GA36_PANEL1" ] && echo "$3/dtbs/a33/$GA36_PANEL1"
}

# ga36_make <zImage> <dtb> <out>
ga36_make() {
	local kn id b
	cat "$1" "$2" > "$3.k" || return 1
	kn=$(wc -c < "$3.k")
	id=$({ cat "$3.k"; le32_bytes "$kn"; zeros 8; } | sha1sum) && id=${id%% *}   # ramdisk and second: empty
	[ ${#id} = 40 ] || return 1
	{
		printf 'ANDROID!'
		# kernel, ramdisk, second (size and address), tags, page, header version, os version
		for b in "$kn" 0x40008000 0 0x41000000 0 0x40f00000 0x40000100 2048 0 0; do le32_bytes $((b)); done
		printf sun8i
		zeros 523      # the rest of the board name (16) and the command line (512)
		while [ -n "$id" ]; do
			b=${id%"${id#??}"} id=${id#??}
			printf "\\$(printf %03o $((0x$b)))"
		done
		zeros 1452     # the rest of the id (32) and of the page
		cat "$3.k"
		[ $((kn % 2048)) = 0 ] || zeros $((2048 - kn % 2048))
	} > "$3" || return 1
	rm -f "$3.k"
	[ "$(wc -c < "$3")" = $((2048 + (kn + 2047) / 2048 * 2048)) ]
}
