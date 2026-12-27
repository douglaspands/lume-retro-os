//! The screen colours (launcher-adjustments D14, the prototype approved on 2026-12-27): the looks
//! and what the display output has to do for each. Only sums here; the launcher writes the result
//! to the display chip (`lume_ui::output`), once, when the choice changes.
//!
//! The steps are the prototype's: saturation around the luma (10% a step), then contrast around
//! the middle grey (3% a step), then the temperature, which only lowers channels so that white
//! never clips. The luma is BT.709's: the RK3326 (R36S) takes no other.

/// The ends of every adjustment.
pub const MAX: i8 = 10;

/// Steps from the factory picture, each from -[`MAX`] to [`MAX`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Adjust {
    pub saturation: i8,
    pub contrast: i8,
    /// above zero warmer, below zero cooler
    pub temperature: i8,
}

const fn look(saturation: i8, contrast: i8, temperature: i8) -> Option<Adjust> {
    Some(Adjust { saturation, contrast, temperature })
}

/// The look of the factory: nothing is written to the hardware.
pub const FACTORY: &str = "std";
/// The look with the player's own adjustments.
pub const CUSTOM: &str = "custom";
/// The looks in the order of the list; None: the player's own.
pub const LOOKS: [(&str, Option<Adjust>); 7] = [
    (FACTORY, look(0, 0, 0)),
    ("vivid", look(5, 2, 0)),
    ("film", look(-2, 2, 5)),
    ("water", look(-5, -4, 0)),
    ("ice", look(0, 0, -6)),
    ("noir", look(-10, 3, 0)),
    (CUSTOM, None),
];

/// What a display output can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Support {
    /// it adds a constant to a channel, which the contrast needs (the R36S; not the GA36)
    pub contrast: bool,
}

/// What goes to the display output; None: the block stays off.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Plan {
    /// the `CTM` property: rows R, G and B
    pub ctm: Option<[f64; 9]>,
    /// the `GAMMA_LUT` property: gain and constant of each channel, after the matrix
    pub lut: Option<[(f64, f64); 3]>,
}

const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

pub fn plan(a: Adjust, support: Support) -> Plan {
    let step = |v: i8| f64::from(v.clamp(-MAX, MAX));
    let (s, t) = (1.0 + step(a.saturation) * 0.1, step(a.temperature));
    let c = if support.contrast { 1.0 + step(a.contrast) * 0.03 } else { 1.0 };
    let gain = if t >= 0.0 { [1.0, 1.0 - 0.012 * t, 1.0 - 0.04 * t] } else { [1.0 + 0.04 * t, 1.0 + 0.02 * t, 1.0] };
    let matrix = |gain: [f64; 3]| std::array::from_fn(|i| gain[i / 3] * (LUMA[i % 3] * (1.0 - s) + if i % 4 == 0 { s } else { 0.0 }));
    if support.contrast {
        Plan {
            ctm: (a.saturation != 0).then(|| matrix([1.0; 3])),
            lut: (a.contrast != 0 || a.temperature != 0).then(|| gain.map(|g| (g * c, g * (1.0 - c) / 2.0))),
        }
    } else {
        Plan { ctm: (a.saturation != 0 || a.temperature != 0).then(|| matrix(gain)), lut: None }
    }
}

/// One entry of the gamma table of `size` entries, in 16 bits.
pub fn lut_entry(line: (f64, f64), i: usize, size: usize) -> u16 {
    ((line.0 * i as f64 / (size.max(2) - 1) as f64 + line.1).clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// A number of the matrix as the kernel takes it: 31.32 bits, sign and magnitude.
pub fn s31_32(v: f64) -> u64 {
    (v.abs() * 4294967296.0).round() as u64 | if v < 0.0 { 1 << 63 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R36S: Support = Support { contrast: true };
    const GA36: Support = Support { contrast: false };

    /// The colour a plan makes of `rgb`.
    fn through(p: &Plan, rgb: [f64; 3]) -> [f64; 3] {
        let m = p.ctm.map_or(rgb, |m| std::array::from_fn(|r| (0..3).map(|c| m[r * 3 + c] * rgb[c]).sum()));
        p.lut.map_or(m, |l| std::array::from_fn(|i| l[i].0 * m[i] + l[i].1))
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    #[test]
    fn the_factory_look_writes_nothing() {
        for hw in [R36S, GA36] {
            assert_eq!(plan(Adjust::default(), hw), Plan::default());
        }
        // the contrast alone does nothing on a chip without it
        assert_eq!(plan(Adjust { contrast: 5, ..Default::default() }, GA36), Plan::default());
    }

    #[test]
    fn greys_keep_their_place() {
        for (id, a) in LOOKS {
            let Some(a) = a else { continue };
            for hw in [R36S, GA36] {
                let p = plan(a, hw);
                let white = through(&p, [1.0; 3]);
                if a.contrast <= 0 || !hw.contrast {
                    assert!(white.iter().all(|v| *v <= 1.0 + 1e-9), "{id}: white clips: {white:?}");
                }
                if a.temperature == 0 {
                    // the saturation leaves every grey as it is, the contrast the middle one
                    assert!(near(through(&p, [0.5; 3]), [0.5; 3]), "{id}");
                }
            }
        }
    }

    #[test]
    fn each_adjustment_goes_to_the_block_that_takes_it() {
        let all = Adjust { saturation: 5, contrast: 2, temperature: -6 };
        // the R36S: a pure saturation matrix (each row adds up to 1), the rest in the table
        let p = plan(all, R36S);
        let m = p.ctm.unwrap();
        assert!(m.chunks(3).all(|r| (r.iter().sum::<f64>() - 1.0).abs() < 1e-9));
        assert!((m[1] - LUMA[1] * -0.5).abs() < 1e-9 && (m[0] - (1.5 - 0.5 * LUMA[0])).abs() < 1e-9);
        let l = p.lut.unwrap();
        assert!((l[2].0 - 1.06).abs() < 1e-9 && (l[2].1 + 0.03).abs() < 1e-9 && l[0].0 < l[1].0);
        // the GA36: one matrix, no table
        let p = plan(all, GA36);
        assert!(p.lut.is_none());
        assert!((p.ctm.unwrap()[..3].iter().sum::<f64>() - 0.76).abs() < 1e-9);
        // black and white: the three channels are the same
        let p = plan(LOOKS[5].1.unwrap(), GA36);
        let c = through(&p, [0.9, 0.2, 0.4]);
        assert!((c[0] - c[1]).abs() < 1e-9 && (c[1] - c[2]).abs() < 1e-9);
    }

    #[test]
    fn numbers_of_the_kernel() {
        assert_eq!((s31_32(1.0), s31_32(-0.5)), (1 << 32, 1 << 63 | 1 << 31));
        assert_eq!((lut_entry((1.0, 0.0), 255, 256), lut_entry((1.0, 0.0), 0, 256)), (65535, 0));
        assert_eq!((lut_entry((1.1, -0.05), 0, 256), lut_entry((1.1, 0.0), 255, 256)), (0, 65535));
    }
}
