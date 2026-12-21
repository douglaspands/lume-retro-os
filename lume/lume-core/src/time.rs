//! Local time of the console (the system's time zone, `localtime_r`) and the few ways the
//! programs print it. One place for the `libc::tm` calls.

/// Seconds since the epoch, as `time(2)` gives them.
pub fn now() -> i64 {
    // SAFETY: time with a null pointer only returns the value
    unsafe { libc::time(std::ptr::null_mut()) as i64 }
}

/// The local time of `epoch` (seconds since the epoch). A time `localtime_r` cannot convert
/// gives the zeroed struct.
pub fn local_tm(epoch: i64) -> libc::tm {
    // SAFETY: localtime_r only writes the given struct
    unsafe {
        let t = epoch as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm
    }
}

/// The local time of `t`, None when `localtime_r` cannot convert it.
pub fn try_local_tm(t: libc::time_t) -> Option<libc::tm> {
    // SAFETY: localtime_r only writes the given struct
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return None;
        }
        Some(tm)
    }
}

/// Local time now as `YYYY-MM-DDTHH:MM:SS` (what `date '+%Y-%m-%dT%H:%M:%S'` prints).
pub fn iso_now() -> String {
    let tm = local_tm(now());
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// "dd/mm hh:mm" (the date of a save state slot, in the three languages)
pub fn day_time(tm: &libc::tm) -> String {
    format!("{:02}/{:02} {:02}:{:02}", tm.tm_mday, tm.tm_mon + 1, tm.tm_hour, tm.tm_min)
}

/// "hh:mm" (24 h)
pub fn time_of_day(tm: &libc::tm) -> String {
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}
