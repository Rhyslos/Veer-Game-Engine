//! The game's random numbers: from a seed, so the same seed gives the same
//! numbers in the same order on every computer, every run. Game code gets
//! its random numbers only from here, never from the computer's clock.

/// A stream of random numbers from a seed (SplitMix64: small, fast, and
/// good enough for games; not for secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Random {
    state: u64,
}

impl Random {
    /// The stream for `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 up to, never reaching, 1.
    pub fn float(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A whole number from `low` to `high`, both included, each as likely;
    /// the two are swapped if `high` is below `low`.
    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        let (low, high) = if high < low { (high, low) } else { (low, high) };
        let span = high.wrapping_sub(low) as u64;
        if span == u64::MAX {
            return self.next_u64() as i64;
        }
        let count = span + 1;
        // Numbers past the last whole multiple of `count` are drawn again,
        // so none comes up more often than the rest.
        let zone = u64::MAX - (u64::MAX % count) - 1;
        loop {
            let n = self.next_u64();
            if n <= zone {
                return low.wrapping_add((n % count) as i64);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let mut a = Random::new(7);
        let mut b = Random::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_ne!(Random::new(7).next_u64(), Random::new(8).next_u64());
    }

    #[test]
    fn the_numbers_are_known_ahead() {
        // Fixed here so a change to the stream, which would change every
        // game's runs, is seen.
        let mut r = Random::new(1);
        assert_eq!(r.next_u64(), 0x910a_2dec_8902_5cc1);
    }

    #[test]
    fn floats_stay_below_one() {
        let mut r = Random::new(3);
        for _ in 0..10_000 {
            let f = r.float();
            assert!((0.0..1.0).contains(&f));
        }
    }

    #[test]
    fn whole_numbers_stay_in_range_and_reach_both_ends() {
        let mut r = Random::new(5);
        let mut seen = [false; 6];
        for _ in 0..1_000 {
            let n = r.int(1, 6);
            assert!((1..=6).contains(&n));
            seen[(n - 1) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
        assert_eq!(r.int(4, 4), 4);
        assert!((-3..=2).contains(&r.int(2, -3)));
        r.int(i64::MIN, i64::MAX);
    }
}
