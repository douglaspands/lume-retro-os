//! Per-output volume scale (device-fixes D9, D10, task 3.4): the user percent (0-100) and its
//! conversion to a mixer control. Pure integer functions.
//!
//! The scale is perceptual: a percent is a gain in dB under the loudest clean position of
//! the control. 100 is 0 dB, 0 is mute. On the GA36 curve each 5% is 1.5 to 3 dB and 5% is
//! about -39 dB; the R36S has one curve and one control description per output (tasks 13.2,
//! 13.4, measured 2026-11-22): speaker ref raw 215 (-15 dB) and 5% at -45 dB under it,
//! headphones ref raw 231 (-9 dB) and 5% at -47 dB under it, steps of 1.5 to 3.5 dB.
//! This is a mirror of `aports/lume-input/volume.h` (lume-input applies the keys); the
//! test `tests/unit/test_volume_scale.py` checks that the curve tables agree.
//!
//! Level file: `ROMS/system/audio/level-<output>` (`speaker` or `headphones`), one decimal
//! integer 0-100 and a newline. The GA36 uses only `speaker`.

pub const STEP_PCT: i32 = 5;
pub const DEFAULT_PCT: i32 = 70;

/// GA36 curve (the default one): gain in milli-dB at 0%, 5%, 10% ... 100%; 0% is mute, its
/// value only keeps the table regular.
pub const CURVE_MDB: [i32; 21] = [
    -96000, -39000, -36000, -33000, -30000, -28000, -26000, -24000, -22000, -20000, -18000,
    -16000, -14000, -12000, -10000, -8000, -6000, -4500, -3000, -1500, 0,
];

/// R36S curves, one per output (tasks 13.2, 13.4, measured by ear on the R36S on 2026-11-22).
/// Speaker: 100% is -15 dB absolute, 5% is -60 dB absolute (45 dB under the ref; below -64 only
/// the amplifier hiss is left). Headphones: 100% is -9 dB absolute, 5% is -56 dB absolute (47 dB
/// under the ref; gone at -65). Steps of 1.5 dB at the top growing to 3.5 dB.
pub const CURVE_R36S_SPEAKER_MDB: [i32; 21] = [
    -96000, -45000, -41500, -38500, -35500, -32500, -30000, -27500, -25000, -22500, -20000,
    -17500, -15000, -13000, -11000, -9000, -7000, -5000, -3000, -1500, 0,
];
pub const CURVE_R36S_HEADPHONES_MDB: [i32; 21] = [
    -96000, -47000, -43500, -40000, -36500, -33000, -30000, -27500, -25000, -22500, -20000,
    -17500, -15000, -13000, -11000, -9000, -7000, -5000, -3000, -1500, 0,
];

/// Which gain table a control uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Ga36,
    R36sSpeaker,
    R36sHeadphones,
}

impl Curve {
    pub fn table(self) -> &'static [i32; 21] {
        match self {
            Curve::Ga36 => &CURVE_MDB,
            Curve::R36sSpeaker => &CURVE_R36S_SPEAKER_MDB,
            Curve::R36sHeadphones => &CURVE_R36S_HEADPHONES_MDB,
        }
    }
}

/// A mixer control as data: raw limits as amixer prints them, the raw of 0 dB (the loudest
/// clean position), the milli-dB of one raw step and its gain curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub lo: i32,
    pub hi: i32,
    pub reference: i32,
    pub mdb_step: i32,
    pub curve: Curve,
}

/// GA36 analog `Headphone` of `GA36MB`: 0-63, 1 dB per step (the driver's TLV, 63 is 0 dB);
/// 54 (-9 dB) is the loudest clean one on the speaker (judged by the user, 2026-11-18).
pub const GA36_HEADPHONE: Control = Control { lo: 0, hi: 63, reference: 54, mdb_step: 1000, curve: Curve::Ga36 };
/// R36S digital `Master` of `rk817int` (0-255, -95 dB to 0 dB, 0.3725 dB per step), one
/// description per output. Measured by ear on 2026-11-22 (tasks 13.2, 13.4): 0 dB (raw 255)
/// distorts on both; the speaker's loudest clean one is -15 dB = raw 215 (5% is raw 94), the
/// headphones' is -9 dB = raw 231 (5% is raw 105).
pub const R36S_SPEAKER: Control = Control { lo: 0, hi: 255, reference: 215, mdb_step: 373, curve: Curve::R36sSpeaker };
pub const R36S_HEADPHONES: Control = Control { lo: 0, hi: 255, reference: 231, mdb_step: 373, curve: Curve::R36sHeadphones };
/// GA36 digital `DAC`, the control of the old volume: 0-192, 0.75 dB per step, 160 is 0 dB.
pub const GA36_DAC_OLD: Control = Control { lo: 0, hi: 192, reference: 160, mdb_step: 750, curve: Curve::Ga36 };

/// Gain of a percent in milli-dB (<= 0) on a curve table; 1-4% hold the 5% gain, 0 is mute
/// (the lowest value).
pub fn db(t: &[i32; 21], pct: i32) -> i32 {
    if pct <= 0 {
        return t[0];
    }
    if pct >= 100 {
        return 0;
    }
    if pct < STEP_PCT {
        return t[1];
    }
    let (i, f) = ((pct / STEP_PCT) as usize, pct % STEP_PCT);
    t[i] + (f * (t[i + 1] - t[i]) + STEP_PCT / 2) / STEP_PCT
}

/// The raw position of a percent: 0 is the minimum, any other percent stays above it.
pub fn raw(c: &Control, pct: i32) -> i32 {
    if pct <= 0 {
        return c.lo;
    }
    let raw = c.reference - (-db(c.curve.table(), pct) + c.mdb_step / 2) / c.mdb_step;
    raw.min(c.reference).max(c.lo + 1)
}

/// The percent (1-100) nearest to a gain in milli-dB; ties go to the lower percent.
pub fn pct_from_db(t: &[i32; 21], mdb: i32) -> i32 {
    let mut best = (1, i32::MAX);
    for p in 1..=100 {
        let d = (db(t, p) - mdb).abs();
        if d < best.1 {
            best = (p, d);
        }
    }
    best.0
}

/// The percent of a raw position of a control: the raw minimum is 0 (mute), above the
/// loudest clean position is 100.
pub fn pct_from_raw(c: &Control, raw: i32) -> i32 {
    if raw <= c.lo {
        0
    } else if raw >= c.reference {
        100
    } else {
        pct_from_db(c.curve.table(), (raw - c.reference) * c.mdb_step)
    }
}

/// One-time conversion of today's digital level: the nearest position of the new scale.
pub fn convert_old(old: &Control, old_raw: i32) -> i32 {
    pct_from_raw(old, old_raw)
}

/// One step of `STEP_PCT` on the grid, as `vol_step` of volume.h (the volume keys): up from
/// 87 is 90, down from 87 is 85; the ends hold.
pub fn step(pct: i32, up: bool) -> i32 {
    let v = if up { (pct / STEP_PCT + 1) * STEP_PCT } else { ((pct + STEP_PCT - 1) / STEP_PCT - 1) * STEP_PCT };
    v.clamp(0, 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_ends_and_curve() {
        for c in [GA36_HEADPHONE, R36S_SPEAKER, R36S_HEADPHONES] {
            assert_eq!(raw(&c, 0), c.lo);
            assert_eq!(raw(&c, 100), c.reference);
            assert!((1..=100).all(|p| raw(&c, p) > c.lo));
            assert!((1..=100).all(|p| raw(&c, p) >= raw(&c, p - 1)));
            // the round trip keeps the gain within one raw step
            let t = c.curve.table();
            assert!((1..=100).all(|p| (db(t, pct_from_raw(&c, raw(&c, p))) - db(t, p)).abs() <= c.mdb_step));
            assert!((1..=100).all(|p| db(t, p) >= db(t, p - 1)));
            // the first step down from 100 is small
            assert!(-db(t, 95) <= 2000);
            assert_eq!(db(t, 0), t[0]);
        }
        assert_eq!(pct_from_raw(&GA36_HEADPHONE, 63), 100);
        assert_eq!(pct_from_raw(&GA36_HEADPHONE, 0), 0);
    }

    #[test]
    fn r36s_master_range_per_output_of_tasks_13_2_and_13_4() {
        // measured by ear on 2026-11-22: speaker 100% is raw 215 (-15 dB) and 5% is raw 94
        // (-60 dB); headphones 100% is raw 231 (-9 dB) and 5% is raw 105 (-56 dB)
        let (s, h) = (R36S_SPEAKER, R36S_HEADPHONES);
        assert_eq!((raw(&s, 100), raw(&s, 5), raw(&s, 0)), (215, 94, 0));
        assert_eq!((raw(&h, 100), raw(&h, 5), raw(&h, 0)), (231, 105, 0));
        // a raw above the ref (255 from an older boot) reads back as 100%
        assert_eq!((pct_from_raw(&s, 255), pct_from_raw(&s, 216), pct_from_raw(&s, 215)), (100, 100, 100));
        assert_eq!((pct_from_raw(&h, 255), pct_from_raw(&h, 232), pct_from_raw(&h, 231)), (100, 100, 100));
        // 1-5% hold the same gain, so the read-back of the 5% raw is the lowest of them
        assert_eq!((pct_from_raw(&s, 94), pct_from_raw(&h, 105)), (1, 1));
        // the same raw is another percent on the other output
        assert_eq!((pct_from_raw(&s, 172), pct_from_raw(&h, 172)), (58, 46));
        // the GA36 curve is untouched
        assert_eq!(raw(&GA36_HEADPHONE, 5), 15);
    }

    #[test]
    fn old_digital_level_converts_to_the_nearest_position() {
        assert_eq!(convert_old(&GA36_DAC_OLD, 160), 100);
        assert_eq!(convert_old(&GA36_DAC_OLD, 166), 100);
        assert_eq!(convert_old(&GA36_DAC_OLD, 154), 85); // -4.5 dB
        assert_eq!(convert_old(&GA36_DAC_OLD, 0), 0);
        assert_eq!(convert_old(&GA36_DAC_OLD, 1), 1);
        assert_eq!(convert_old(&R36S_SPEAKER, 255), 100);
    }

    #[test]
    fn steps_stay_on_the_grid() {
        assert_eq!((step(87, true), step(87, false)), (90, 85));
        assert_eq!((step(85, true), step(85, false)), (90, 80));
        assert_eq!((step(100, true), step(0, false)), (100, 0));
        assert_eq!((step(3, true), step(3, false)), (5, 0));
    }
}
