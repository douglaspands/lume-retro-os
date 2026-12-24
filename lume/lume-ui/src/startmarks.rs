//! Where the launcher's start goes (fast-boot 5.1): the moment of each step, written as one line
//! of the frontend log after the first frame. Nothing but a clock read per step.

pub struct StartMarks {
    begin: u64,
    last: u64,
    text: String,
}

impl StartMarks {
    /// `now`: microseconds of the kernel's clock (`lume_core::steptimes::monotonic_us`).
    pub fn new(now: u64) -> StartMarks {
        StartMarks { begin: now, last: now, text: String::new() }
    }

    /// The step `name` ended at `now`.
    pub fn mark(&mut self, name: &str, now: u64) {
        use std::fmt::Write;
        let _ = write!(self.text, " {name} {}", now.saturating_sub(self.last) / 1000);
        self.last = now;
    }

    /// `start at 11.803 s: catalog 120 sdl 200 = 320 ms`
    pub fn line(&self) -> String {
        format!(
            "start at {}.{:03} s:{} = {} ms",
            self.begin / 1_000_000,
            self.begin / 1000 % 1000,
            self.text,
            self.last.saturating_sub(self.begin) / 1000
        )
    }
}

#[cfg(test)]
mod tests {
    use super::StartMarks;

    #[test]
    fn each_step_counts_from_the_one_before() {
        let mut m = StartMarks::new(11_803_400);
        m.mark("catalog", 11_923_400);
        m.mark("sdl", 12_123_900);
        assert_eq!(m.line(), "start at 11.803 s: catalog 120 sdl 200 = 320 ms");
    }
}
