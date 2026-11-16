//! Injectable randomness. Production can wrap any CSPRNG; tests use
//! [`SplitMix64`] with a fixed seed or [`ScriptedRng`] to force outcomes.

/// Uniform `u32` source. Default helpers avoid modulo bias.
pub trait DomainRng {
    fn next_u32(&mut self) -> u32;

    /// Uniform integer in `0..upper`. `upper <= 1` yields 0 and does not
    /// draw, so a one-card pool does not consume the script.
    fn below(&mut self, upper: u32) -> u32 {
        if upper <= 1 {
            return 0;
        }
        let zone = u32::MAX - (u32::MAX % upper);
        loop {
            let value = self.next_u32();
            if value < zone {
                return value % upper;
            }
        }
    }

    fn gen_index(&mut self, len: usize) -> usize {
        if len <= 1 {
            0
        } else {
            self.below(len as u32) as usize
        }
    }
}

impl<R: DomainRng + ?Sized> DomainRng for &mut R {
    fn next_u32(&mut self) -> u32 {
        (**self).next_u32()
    }
}

/// SplitMix64. A seed fully determines the stream, including seed 0.
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn seed_from_u64(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl DomainRng for SplitMix64 {
    fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }
}

/// Plays back scripted `u32`s and then repeats `after`.
#[derive(Debug, Clone)]
pub struct ScriptedRng {
    values: Vec<u32>,
    index: usize,
    after: u32,
}

impl ScriptedRng {
    pub fn new(values: Vec<u32>) -> Self {
        Self {
            values,
            index: 0,
            after: 0,
        }
    }

    /// Every draw is `value`. Useful for "always the first weight bucket".
    pub fn always(value: u32) -> Self {
        Self {
            values: Vec::new(),
            index: 0,
            after: value,
        }
    }
}

impl DomainRng for ScriptedRng {
    fn next_u32(&mut self) -> u32 {
        if let Some(value) = self.values.get(self.index).copied() {
            self.index += 1;
            value
        } else {
            self.after
        }
    }
}

pub fn shuffle<T>(rng: &mut impl DomainRng, items: &mut [T]) {
    for i in (1..items.len()).rev() {
        let j = rng.gen_index(i + 1);
        items.swap(i, j);
    }
}
