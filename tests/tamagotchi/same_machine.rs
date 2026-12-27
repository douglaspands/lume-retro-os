//! Two consoles with the same buttons, one on the original interpreter and one with the fast paths of
//! Lume (the waiting loops jumped, the everyday instructions decoded once or turned into native code): the same machine and the
//! same picture after each frame.  same_machine DUMP KEY FRAMES
//! With QUIET=A-B nobody touches the consoles from frame A to frame B: they fall asleep, and
//! the first button at the end wakes them (or the alarm of their calendar). Each change is printed.
use tama_paradise::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dump = std::fs::read(&a[1]).unwrap();
    let key = u32::from_str_radix(std::fs::read_to_string(&a[2]).unwrap().trim(), 16).unwrap();
    let frames: u32 = a[3].parse().unwrap();
    unsafe {
        let new = || pdz_create(dump.as_ptr(), dump.len(), key, 1);
        std::env::set_var("PDZ_EVERY_TURN", "1");
        let plain = new();
        std::env::remove_var("PDZ_EVERY_TURN");
        // native code (ARM only) serves the peripherals at the very cycle of the interpreter
        // (LOOSE: as the player has it, a few instructions later: only what is printed can be compared)
        let loose = std::env::var_os("LOOSE").is_some();
        if !loose {
            std::env::set_var("PDZ_EXACT", "1");
        }
        let fast = new();
        assert!(!plain.is_null() && !fast.is_null());
        let (mut took, mut jumped, mut worst) = ([0.0f64; 2], 0u64, 0.0f64);
        let mut seed = 12345u32;
        let mut mask = 0u8;
        let quiet = std::env::var("QUIET").unwrap_or("0-0".into());
        let (from, to) = quiet.split_once('-').unwrap();
        let quiet: std::ops::Range<u32> = from.parse().unwrap()..to.parse().unwrap();
        let (mut asleep, mut same) = (0, 0);
        for f in 0..frames {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = seed >> 16;
            if f % 24 == 0 {
                mask = if r % 3 == 0 { 0 } else { 1 << (r / 3 % 4) };
            } else if f % 24 == 6 {
                mask = 0;
            }
            if quiet.contains(&f) {
                mask = 0;
            }
            let mut states = [0u64; 2];
            let mut pictures = [vec![0u16; 1 << 16], vec![0u16; 1 << 16]];
            let mut sound = [vec![0i16; 4096], vec![0i16; 4096]];
            for (i, m) in [plain, fast].into_iter().enumerate() {
                pdz_buttons(m, mask);
                if f % 31 == 9 && !quiet.contains(&f) {
                    pdz_dial(m, if r & 64 != 0 { 1 } else { -1 });
                }
                pdz_clock(m, 1_790_000_000 + (f / 60) as u64 + (f / 3000) as u64 * 3600);
                let t = std::time::Instant::now();
                pdz_run(m, 16_666);
                let t = t.elapsed().as_secs_f64();
                took[i] += t;
                if i == 1 && f > 60 { worst = worst.max(t); }
                pdz_frame(m, pictures[i].as_mut_ptr(), 1 << 16);
                let n = pdz_audio(m, sound[i].as_mut_ptr(), 4096);
                sound[i].truncate(n as usize);
                states[i] = pdz_debug_state(m, &mut jumped);
            }
            same += (pictures[0] == pictures[1]) as u32;
            assert!(loose || states[0] == states[1] && pictures[0] == pictures[1] && sound[0] == sound[1], "different at frame {f}");
            if pdz_sleeping(fast) != asleep {
                asleep = pdz_sleeping(fast);
                let sum = pictures[1].iter().fold(0u32, |h, &p| h.wrapping_mul(31).wrapping_add(p as u32));
                println!("frame {f}: {}, picture {sum:08x}", if asleep != 0 { "asleep" } else { "awake" });
            } else if !quiet.is_empty() && f % 300 == 0 {
                let sum = pictures[1].iter().fold(0u32, |h, &p| h.wrapping_mul(31).wrapping_add(p as u32));
                println!("frame {f}: picture {sum:08x}");
            }
            if f % 600 == 599 {
                println!("frame {}: {same} pictures the same; {:.2} ms a frame, was {:.2}; worst {:.2}; {:.1}% of the cycles jumped", f + 1,
                    took[1] * 1000.0 / 600.0, took[0] * 1000.0 / 600.0, worst * 1000.0, jumped as f64 * 100.0 / (f as f64 * 1_600_000.0));
                took = [0.0; 2];
            }
        }
    }
}
