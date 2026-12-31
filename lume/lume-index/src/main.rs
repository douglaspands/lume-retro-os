//! lume-index command line (lume-launcher D4; the cards, second-card 2.3):
//!
//! ```text
//! lume-index [--card 1|2|all] [--tile WxH] [--force] [--progress] [--wait-game LOCK] [SYSTEM...]
//!                                                  scan (all systems by default)
//! lume-index --touch SYSTEM PATH [--card 1|2] [--code CODE --code-slots N] [--core CORE --slots 1,auto]  after a game
//! lume-index --favorite SYSTEM PATH [--card 1|2] on|off
//! ```
//!
//! Without `--card` it is card 1. Card 2 is used only while lume-card says `slot2 ready`: `--card 2`
//! on another state is an error and nothing is written; `--card all` is card 1, then card 2 when it
//! is ready.
//!
//! `--wait-game LOCK` is the scan of the background (the services, the launcher): it sleeps while a
//! game is open, by lume-run's lock (lume_core::gamelock), and goes on in the launcher (turn.rs).
//!
//! Paths come from LUME_STORAGE, LUME_STORAGE2, LUME_CATALOG, LUME_SHARE and LUME_RUN
//! (lume_core::paths). The scan ends with one line on stderr and in events.log (category `index`)
//! with the number of games per system, never a game name (card 2's starts with `card2`):
//! `index OK scan systems=16 games=52 added=2 failed=0 ms=410 nes=40 snes=12`.

use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lume_core::gameid::Card;
use lume_core::paths::Root;
use lume_core::log;
use lume_index::card2::Card2;
use lume_index::{thumbs::Tile, turn::Turn, Ctx, SystemResult, DEFAULT_TILE, PROG};

fn usage() -> ExitCode {
    eprintln!("usage: lume-index [--card 1|2|all] [--tile WxH] [--force] [--progress] [--wait-game LOCK] [SYSTEM...]");
    eprintln!("       lume-index --touch SYSTEM PATH [--card 1|2] [--code CODE --code-slots N] [--core CORE --slots SLOT,...]");
    eprintln!("       lume-index --favorite SYSTEM PATH [--card 1|2] on|off");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let loaded = match lume_core::catalog::load_all(PROG, false) {
        Ok(l) => l,
        Err(e) => {
            log::line(PROG, &format!("catalog not loaded: {e}"));
            return ExitCode::FAILURE;
        }
    };
    let ctx = Ctx { storage: lume_core::paths::storage(), catalog: loaded.catalog, tile: DEFAULT_TILE };
    if matches!(args.first().map(String::as_str), Some("--touch" | "--favorite")) {
        return edit(ctx, &args);
    }

    let (mut one, mut two, mut all) = (true, false, false);
    let (mut tile, mut force, mut progress, mut ids) = (DEFAULT_TILE, false, false, Vec::new());
    let mut turn = Turn::now();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--force" => force = true,
            "--progress" => progress = true,
            "--wait-game" => match it.next() {
                Some(f) => turn = Turn::behind(f),
                None => return usage(),
            },
            "--card" => {
                (one, two, all) = match it.next().as_deref() {
                    Some("1") => (true, false, false),
                    Some("2") => (false, true, false),
                    Some("all") => (true, true, true),
                    _ => return usage(),
                }
            }
            "--tile" => match it.next().as_deref().and_then(Tile::parse) {
                Some(t) => tile = t,
                None => return usage(),
            },
            s if s.starts_with('-') => return usage(),
            _ => ids.push(a),
        }
    }
    let card2 = match two.then(|| Card2::open(&lume_core::cardreq::request_dir(), card2_ctx(&ctx, tile))) {
        Some(Err(e)) if !all => {
            log::line(PROG, &e);
            return ExitCode::FAILURE;
        }
        c => c.and_then(Result::ok),
    };
    let ctx = Ctx { tile, ..ctx };

    // with both cards the count of the progress goes over both
    let cards = one as usize + card2.is_some() as usize;
    let show = |before: usize| {
        move |i: usize, n: usize, id: &str| {
            if progress {
                // the launcher that reads it may be gone (a game opened): the scan goes on
                let _ = writeln!(std::io::stdout(), "progress {} {} {id}", before * n + i, cards * n);
            }
        }
    };
    let mut ok = true;
    if one {
        let start = Instant::now();
        ok &= summary("scan", &lume_index::update_all_in_turn(&ctx, &ids, force, &turn, show(0)), start, turn.take_waited());
    }
    if let Some(c) = card2 {
        let start = Instant::now();
        match c.update_in_turn(&ids, force, &turn, show(cards - 1)) {
            Ok(results) => ok &= summary("card2 scan", &results, start, turn.take_waited()),
            Err(e) => {
                let line = format!("card2 scan stopped: {e}");
                log::line(PROG, &line);
                lume_core::events::append("index", false, &line);
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn card2_ctx(ctx: &Ctx, tile: Tile) -> Ctx {
    Ctx { storage: lume_core::paths::storage2(), catalog: ctx.catalog.clone(), tile }
}

/// `--touch` and `--favorite`: one game of one card.
fn edit(ctx: Ctx, args: &[String]) -> ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let [what, system, path, rest @ ..] = args.as_slice() else { return usage() };
    let (card, rest) = match rest {
        ["--card", c, rest @ ..] => match Card::parse(c) {
            Some(c) => (c, rest),
            None => return usage(),
        },
        rest => (Card::One, rest),
    };
    let (code, rest) = match (*what, rest) {
        ("--touch", ["--code", code, "--code-slots", n, rest @ ..]) => match n.parse() {
            Ok(slots) => (Some(lume_core::gamefiles::Code { states: code.to_string(), slots }), rest),
            Err(_) => return usage(),
        },
        _ => (None, rest),
    };
    let slots = match (*what, rest) {
        ("--touch", []) | ("--favorite", ["on" | "off"]) => None,
        ("--touch", ["--core", core, "--slots", slots]) => Some((*core, *slots)),
        _ => return usage(),
    };
    let card2 = match card {
        Card::One => None,
        Card::Two => match Card2::open(&lume_core::cardreq::request_dir(), card2_ctx(&ctx, ctx.tile)) {
            Ok(c) => Some(c),
            Err(e) => return report(Err(e)),
        },
    };
    if *what == "--favorite" {
        let on = rest == ["on"];
        return report(match &card2 {
            None => lume_index::set_favorite(&ctx, system, path, on),
            Some(c) => c.set_favorite(system, path, on),
        });
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Some(code) = code {
        // how the emulator names the files of this game, for the app that copies them
        let of = card2.as_ref().map(Card2::ctx).unwrap_or(&ctx);
        let key = lume_index::gamelist::normalize(path, &of.roms().join(system));
        if let Err(e) = lume_core::gamefiles::record_code(&Root::at(card, of.storage.clone()), system, &key, &code) {
            log::line(PROG, &format!("code of the game not recorded: {e}"));
        }
    }
    if let Some((core, slots)) = slots {
        // the save state slots this game changed, with the core that wrote them
        let of = card2.as_ref().map(Card2::ctx).unwrap_or(&ctx);
        let key = lume_index::gamelist::normalize(path, &of.roms().join(system));
        let slots: Vec<&str> = slots.split(',').filter(|s| !s.is_empty()).collect();
        if let Err(e) = lume_core::states::record(&of.card(), system, &key, core, &slots) {
            log::line(PROG, &format!("state slots not recorded: {e}"));
        }
    }
    report(match &card2 {
        None => lume_index::touch(&ctx, system, path, now),
        Some(c) => c.touch(system, path, now),
    })
}

/// The closing line of one card, in the log and in events.log; false with a system that failed.
/// `waited`: of the time since `start`, what went by with a game open.
fn summary(what: &str, results: &[(String, Result<SystemResult, String>)], start: Instant, waited: Duration) -> bool {
    let mut counts = Vec::new();
    let (mut total, mut added, mut failed) = (0, 0, 0);
    for (id, r) in results {
        match r {
            Ok(r) => {
                total += r.games;
                added += r.added;
                if r.games > 0 {
                    counts.push(format!("{id}={}", r.games));
                }
            }
            Err(e) => {
                failed += 1;
                log::line(PROG, &format!("{id}: {e}"));
            }
        }
    }
    let summary = format!(
        "{what} systems={} games={total} added={added} failed={failed} ms={} {}",
        results.len(),
        start.elapsed().saturating_sub(waited).as_millis(),
        counts.join(" ")
    );
    let summary = summary.trim_end();
    log::line(PROG, summary);
    // events.log: games per system only, never a name
    lume_core::events::append("index", failed == 0, summary);
    failed == 0
}

fn report(r: Result<(), String>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::line(PROG, &e);
            ExitCode::FAILURE
        }
    }
}
