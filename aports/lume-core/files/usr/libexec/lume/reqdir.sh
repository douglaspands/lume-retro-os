# The server side of a request folder of a root helper (lume-btd's /run/lume/bt, lume-netd's
# /run/lume/net; the client is lume-core's reqdir.rs). The launcher (user game) writes the
# request "req.<id>" (id: 1 to 20 digits) as a hidden temporary renamed into place; inotifyd
# hands its name to the helper, which moves it into a folder only root reaches before checking
# it, and answers with "reply.<id>": "ok" or "fail <reason>" on the first line, then data lines.
# The verbs, their fields and their answers belong to each helper. Loaded after lib.sh and
# logs.sh (log, event). Only builtins on the way of a request's text: the Wi-Fi password never
# reaches a process.

# reqdir_init <dir> <work> <group> <name>: the request folder root:<group> 0770 without the
# answers of a previous run, and an empty work folder 0700 (<name> names the helper in the log)
reqdir_init() {
	mkdir -p "$1"
	chown "root:$3" "$1" 2>/dev/null ||
		log "$4: cannot give $1 to the group $3"
	chmod 0770 "$1"
	rm -f "$1"/reply.* "$1"/.reply.*
	rm -rf "$2"
	mkdir -p "$2" && chmod 0700 "$2"
}

# reqdir_pending <dir> <handler>: the requests already in the folder, each as an inotifyd
# event "<handler> w <dir> <name>"
reqdir_pending() {
	local f
	for f in "$1"/*; do
		[ -e "$f" ] || [ -L "$f" ] || continue
		"$2" w "$1" "${f##*/}"
	done
}

# reqdir_take <dir> <work> <category> <name>: the request <name> moved into <work> as
# req.<id>, with RD_ID and RD_WORK set. A name that is not a request is removed, with an event
# of <category>. Fails when there is nothing to serve (a refused name, no work folder, or a
# request taken already by an earlier event or gone).
reqdir_take() {
	local name="$4" id shown
	RD_ID="" RD_WORK=""
	id=${name#req.}
	case "$name" in req.*) ;; *) id="" ;; esac
	case "$id" in '' | *[!0-9]*) id="" ;; esac
	if [ -z "$id" ] || [ ${#id} -gt 20 ]; then
		[ -e "$1/$name" ] || [ -L "$1/$name" ] || return 1
		rm -rf "$1/$name"
		shown=$(printf '%s' "$name" | tr -c 'A-Za-z0-9._-' '?' | cut -c1-32)
		event "$3" FAIL "refused request: $shown"
		return 1
	fi
	mkdir -p "$2" && chmod 0700 "$2" || {
		event "$3" FAIL "request: no work folder"
		return 1
	}
	RD_WORK="$2/req.$id"
	rm -rf "$RD_WORK"
	# taken already (a second event for the same file) or gone: nothing to do
	mv -f "$1/$name" "$RD_WORK" 2>/dev/null || return 1
	RD_ID=$id
	return 0
}

# reqdir_check_file <file> <user> <max bytes>: a regular file of <user>, not larger than
# <max bytes>; on a refusal REASON holds why
reqdir_check_file() {
	local uid want size
	[ -L "$1" ] && { REASON="not a regular file"; return 1; }
	[ -f "$1" ] || { REASON="not a regular file"; return 1; }
	uid=$(stat -c %u "$1" 2>/dev/null)
	want=$(id -u "$2" 2>/dev/null)
	if [ -z "$uid" ] || [ -z "$want" ] || [ "$uid" != "$want" ]; then
		REASON="not owned by $2"
		return 1
	fi
	size=$(stat -c %s "$1" 2>/dev/null)
	if [ -z "$size" ] || [ "$size" -gt "$3" ]; then
		REASON="too large"
		return 1
	fi
	return 0
}

# reqdir_reply <dir> <work> <group> <id> <text>: the answer written in the root folder, then
# moved into place (the user cannot plant a link where root writes)
reqdir_reply() {
	local tmp="$2/.reply.$$"
	printf '%s\n' "$5" > "$tmp" || return 1
	chgrp "$3" "$tmp" 2>/dev/null
	chmod 0640 "$tmp"
	mv -f "$tmp" "$1/reply.$4"
}
