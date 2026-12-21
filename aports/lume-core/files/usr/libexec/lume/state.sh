# Shell side of the service state contract (docs/SERVICOS.md, section 19; the reader is
# lume-core's contract.rs). For a state that more than one process of a service writes: each
# process keeps its own part as a one-line file in a folder only root reaches (one file per key,
# the file name is the key), and publishes the whole state from all the parts. Standalone
# (ash/busybox, no lib.sh): jack and btaudio load it without the rest of the libraries.
#
#   state_part <parts> <key> [<value>]        sets the part (no value: the key alone)
#   state_unpart <parts> <key>                takes the part away
#   state_publish <state file> <version> <parts> [<pid>]
#
# state_publish writes `version <n>`, then `<key> <value>` for each part in the order of the
# names, then `pid <pid>` when given, to a hidden temporary renamed over <state file>. It holds a
# lock (a folder in <parts>) while it reads the parts and writes, so two publishers never leave
# the older text behind: the last one to publish saw every part set before it. A lock left by a
# process that died is taken after about a second.
#
# A value is cut to what the contract allows (printable ASCII, no space at either end), so a
# message of a program never makes the reader refuse the whole state.

# _state_value <text>: the text as a contract value, in STATE_VALUE
_state_value() {
	STATE_VALUE=$(printf '%s' "$1" | tr -c ' -~' '?')
	STATE_VALUE=${STATE_VALUE#"${STATE_VALUE%%[! ]*}"}
	STATE_VALUE=${STATE_VALUE%"${STATE_VALUE##*[! ]}"}
}

state_part() {  # <parts> <key> [<value>]
	local tmp="$1/.$2.tmp.$$"
	mkdir -p "$1" || return 1
	_state_value "${3:-}"
	printf '%s\n' "$STATE_VALUE" > "$tmp" && mv -f "$tmp" "$1/$2" || {
		rm -f "$tmp"
		return 1
	}
}

state_unpart() {  # <parts> <key>
	rm -f "$1/$2"
}

state_publish() {  # <state file> <version> <parts> [<pid>]
	local file=$1 parts=$3 tmp f k v n=0 rc=0
	tmp="${file%/*}/.${file##*/}.tmp.$$"
	mkdir -p "$parts" "${file%/*}" || return 1
	while ! mkdir "$parts/.lock" 2>/dev/null; do
		n=$((n + 1))
		if [ "$n" -ge 50 ]; then
			rmdir "$parts/.lock" 2>/dev/null
			n=0
		fi
		sleep 0.02
	done
	{
		printf 'version %s\n' "$2"
		for f in "$parts"/*; do
			[ -f "$f" ] || continue
			k=${f##*/}
			v=
			read -r v < "$f"
			if [ -n "$v" ]; then printf '%s %s\n' "$k" "$v"; else printf '%s\n' "$k"; fi
		done
		[ -z "${4:-}" ] || printf 'pid %s\n' "$4"
	} > "$tmp" && mv -f "$tmp" "$file" || {
		rm -f "$tmp"
		rc=1
	}
	rmdir "$parts/.lock" 2>/dev/null
	return $rc
}
