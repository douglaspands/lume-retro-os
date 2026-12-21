# The service side of the channel contract (docs/SERVICOS.md, section 19) for the root helpers
# that answer the launcher: lume-btd (/run/lume/bt) and lume-netd (/run/lume/net). The client is
# lume-core's reqstate.rs. Loaded after lib.sh and logs.sh (log, event, uptime_cs, fifo_open).
#
# The service folder is root:<group> 2750 (the group reads, nobody but root writes in it) and has
# two channels:
#   cmd    a FIFO root:<group> 0620, one request per line, "verb key=value ... id=<n> by=<n>",
#          read by the service (fd 3 of its loop); the launcher never creates it
#   state  the whole state, "version <n>" first, then "key value" lines, replaced at once
#          (a temporary of the same folder renamed in), mode 0640, group <group>
# There is no answer on cmd: the answer to the request "id=<n>" is the pair of lines
# "reply <n> ok" or "reply <n> fail <reason>" and "data <n> <line>" in the next state, kept
# until newer answers push it out. "by=<n>" is the uptime second after which nobody waits for
# the answer any more: a request taken later is dropped (what the old request folder did by
# withdrawing the file). A request without an id (the console's own tool, a hand-written line) is answered
# under id 0, so its outcome can be read in the state like any other.
#
# The state is the join of pieces, one file each in the work folder (root only, 0700) written
# by whoever owns it: the daemon, a job process, the reconnection. Whoever changes a piece joins
# them all again under a lock (a file made with noclobber), so two writers never lose an update.

SVC_REPLIES="" SVC_NREPLIES=0

# svc_init <dir> <work> <group> <name> <version> <pieces>: a new service folder, an empty work
# folder, the first state (the service is up) and the cmd FIFO, open on fd 3. <pieces> is the
# list of piece names, in the order they appear in the state.
svc_init() {
	SVC_DIR=$1 SVC_WORK=$2 SVC_GROUP=$3 SVC_NAME=$4 SVC_VERSION=$5 SVC_PIECES=$6
	rm -rf "$SVC_DIR" "$SVC_WORK"
	mkdir -p "$SVC_DIR" "$SVC_WORK"
	chown "root:$SVC_GROUP" "$SVC_DIR" 2>/dev/null ||
		log "$SVC_NAME: cannot give $SVC_DIR to the group $SVC_GROUP"
	chmod 2750 "$SVC_DIR"
	chmod 0700 "$SVC_WORK"
	SVC_REPLIES="" SVC_NREPLIES=0
	echo $$ > "$SVC_WORK/svc.pid"
	svc_compose
	fifo_open "$SVC_DIR/cmd" 0620 "$SVC_GROUP"
}

# svc_compose: the state again, from the pieces. One writer at a time: the lock is a file made
# with noclobber that holds its owner's pid; a lock whose owner died (a job stopped in the
# middle of it) is taken over at once, and any lock after about two seconds.
svc_compose() {
	local text="version $SVC_VERSION" pid="" owner p k v tmp i=0 lock="$SVC_WORK/state.lock"
	while ! (set -C; echo $$ > "$lock") 2>/dev/null; do
		[ -d "$SVC_WORK" ] || return 1
		owner=""
		[ -r "$lock" ] && read -r owner < "$lock"
		i=$((i + 1))
		if { [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; } || [ "$i" -gt 100 ]; then
			rm -f "$lock"
			i=0
			continue
		fi
		sleep 0.02
	done
	[ -r "$SVC_WORK/svc.pid" ] && read -r pid < "$SVC_WORK/svc.pid"
	[ -z "$pid" ] || text="$text
pid $pid"
	for p in $SVC_PIECES; do
		[ -r "$SVC_WORK/p.$p" ] || continue
		# read takes the blanks at both ends off the value: a line never ends in a space
		while read -r k v; do
			[ -n "$k" ] || continue
			text="$text
$k${v:+ $v}"
		done < "$SVC_WORK/p.$p"
	done
	tmp="$SVC_DIR/.state.tmp.$$"
	(umask 027; printf '%s\n' "$text" > "$tmp") && mv -f "$tmp" "$SVC_DIR/state" || rm -f "$tmp"
	rm -f "$lock"
	return 0
}

# svc_put <name> <text>: the piece <name> becomes <text> (lines "key value", no version); the
# state does not change until the next svc_compose
svc_put() {
	local tmp="$SVC_WORK/.p.$1.$$"
	printf '%s\n' "$2" > "$tmp" && mv -f "$tmp" "$SVC_WORK/p.$1" || {
		rm -f "$tmp"
		return 1
	}
}

# svc_piece <name> <text>: svc_put, then the state is composed again
svc_piece() {
	svc_put "$1" "$2" && svc_compose
}

# svc_parse <line>: Q_VERB, Q_ID and Q_BY of a request; every other "key=value" word goes to the
# service's parse_field <key> <value> (which sets its F_* variables, or sets REASON and fails).
# A key twice, a word without "=", an id or a time that is not a number: refused, REASON says
# why. The id is read first, so a request refused for another word is still answered under its
# id. No process: the Wi-Fi password rides in this line.
svc_parse() {
	local line=$1 rest="" tok key seen=" "
	Q_VERB="" Q_ID="" Q_BY="" REASON=""
	Q_VERB=${line%% *}
	case "$line" in *" "*) rest=${line#* } ;; esac
	set -f
	# shellcheck disable=SC2086
	set -- $rest
	set +f
	for tok in "$@"; do
		case "$tok" in id=*)
			case "${tok#id=}" in '' | *[!0-9]*) ;; *) [ ${#tok} -le 23 ] && Q_ID=${tok#id=} ;; esac ;;
		esac
	done
	case "$Q_VERB" in '' | *[!a-z0-9_.-]*) REASON="bad line"; return 1 ;; esac
	for tok in "$@"; do
		case "$tok" in *=*) ;; *) REASON="bad line"; return 1 ;; esac
		key=${tok%%=*}
		case "$seen" in *" $key "*) REASON="field twice"; return 1 ;; esac
		seen="$seen$key "
		case "$key" in
		id | by)
			case "${tok#*=}" in '' | *[!0-9]*) REASON="bad $key"; return 1 ;; esac
			[ ${#tok} -le $((${#key} + 21)) ] || { REASON="bad $key"; return 1; }
			if [ "$key" = id ]; then Q_ID=${tok#*=}; else Q_BY=${tok#*=}; fi ;;
		*) parse_field "$key" "${tok#*=}" || return 1 ;;
		esac
	done
	return 0
}

# svc_late: the request is past its "by" second (nobody waits for the answer any more)
svc_late() {
	[ -n "$Q_BY" ] && [ ${#Q_BY} -le 12 ] || return 1
	uptime_cs
	[ $((LUME_UP / 100)) -gt "$Q_BY" ]
}

# svc_reply <id> <ok|fail reason> [<data lines>]: the answer to a request, in the state. The
# newest SVC_KEEP answers stay (and at most SVC_KEEP_BYTES, the newest always); no id: id 0.
SVC_KEEP=${SVC_KEEP:-6}
SVC_KEEP_BYTES=${SVC_KEEP_BYTES:-6000}
svc_reply() {
	local id=${1:-0} block line
	block="reply $id $2"
	while IFS= read -r line; do
		[ -n "$line" ] || continue
		block="$block
data $id $line"
	done <<EOF
${3:-}
EOF
	SVC_REPLIES="$SVC_REPLIES$block
"
	SVC_NREPLIES=$((SVC_NREPLIES + 1))
	while [ "$SVC_NREPLIES" -gt 1 ] && { [ "$SVC_NREPLIES" -gt "$SVC_KEEP" ] || [ ${#SVC_REPLIES} -gt "$SVC_KEEP_BYTES" ]; }; do
		# the oldest answer: its first line, then the lines up to the next "reply"
		SVC_REPLIES=${SVC_REPLIES#*
}
		while [ -n "$SVC_REPLIES" ]; do
			case "$SVC_REPLIES" in reply\ *) break ;; esac
			SVC_REPLIES=${SVC_REPLIES#*
}
		done
		SVC_NREPLIES=$((SVC_NREPLIES - 1))
	done
	svc_piece replies "${SVC_REPLIES%
}"
}
