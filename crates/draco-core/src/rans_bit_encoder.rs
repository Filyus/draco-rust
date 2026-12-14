//! Binary (two-symbol) rANS encoder.
//!
//! [`RAnsBitEncoder`] is the encode-side counterpart of `RAnsBitDecoder`: it
//! buffers boolean bits, estimates the zero probability, and rANS-encodes them.
//! Port of Draco's `rans_bit_encoder.h`.

use crate::ans::{AnsCoder, ANS_IO_BASE, ANS_L_BASE, ANS_P8_PRECISION};
use crate::bit_utils::{count_one_bits32, reverse_bits32};
use crate::encoder_buffer::EncoderBuffer;

/// Precomputed Alverson reciprocal step for binary rABS encoding.
///
/// `state / prob` becomes `(state * reciprocal) >> (32 + shift)` with
/// `reciprocal = ceil(2^(31 + l) / prob)` and `l = bitlen(prob - 1)`. The
/// error of the rounded-up reciprocal is below `prob <= 2^l`, which keeps the
/// quotient exact for every `state < 2^31`; the rABS state stays below
/// `ANS_L_BASE * ANS_IO_BASE = 2^20`. `prob == 1` has no such reciprocal and
/// folds the division into `bias` instead (`quot = state - 1`).
#[derive(Clone, Copy)]
struct RabsStep {
    renorm_bound: u32,
    reciprocal: u32,
    shift: u32,
    bias: u32,
    complement: u32,
}

impl RabsStep {
    /// The steps for a zero bit and a one bit at zero probability `p0`,
    /// indexed by the bit.
    #[inline]
    fn pair(p0: u32) -> [Self; 2] {
        let p1 = ANS_P8_PRECISION - p0;
        [Self::new(p0, p1, p1), Self::new(p1, p0, 0)]
    }

    #[inline]
    fn new(prob: u32, complement: u32, bias: u32) -> Self {
        let renorm_bound = (ANS_L_BASE / ANS_P8_PRECISION) * ANS_IO_BASE * prob;
        if prob < 2 {
            return Self {
                renorm_bound,
                reciprocal: u32::MAX,
                shift: 0,
                bias: bias + ANS_P8_PRECISION - 1,
                complement,
            };
        }
        let shift = 32 - (prob - 1).leading_zeros();
        Self {
            renorm_bound,
            reciprocal: ((1u64 << (shift + 31)).div_ceil(u64::from(prob))) as u32,
            shift: shift - 1,
            bias,
            complement,
        }
    }

    #[inline(always)]
    fn write(self, state: u32, buf: &mut Vec<u8>) -> u32 {
        let mut s = state;
        if s >= self.renorm_bound {
            buf.push((s & 0xFF) as u8);
            s >>= 8;
        }
        let quot = (((u64::from(s) * u64::from(self.reciprocal)) >> 32) as u32) >> self.shift;
        s + self.bias + quot * self.complement
    }
}

#[derive(Default)]
pub struct RAnsBitEncoder {
    /// Number of `true` bits recorded; zero count is derived from total length
    /// (`bits.len() * 32 + num_local_bits`) in `end_encoding`, keeping
    /// `encode_bit` branch-free on the bit value.
    one_count: u64,
    bits: Vec<u32>,
    local_bits: u32,
    num_local_bits: u32,
}

impl RAnsBitEncoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_encoding(&mut self) {
        self.clear();
    }

    pub fn clear(&mut self) {
        self.one_count = 0;
        self.bits.clear();
        self.local_bits = 0;
        self.num_local_bits = 0;
    }

    pub fn encode_bit(&mut self, bit: bool) {
        let b = u32::from(bit);
        self.one_count += u64::from(b);
        self.local_bits |= b << self.num_local_bits;
        self.num_local_bits += 1;

        if self.num_local_bits == 32 {
            self.bits.push(self.local_bits);
            self.num_local_bits = 0;
            self.local_bits = 0;
        }
    }

    pub fn encode_least_significant_bits32(&mut self, nbits: u32, value: u32) {
        assert!(nbits <= 32);
        assert!(nbits > 0);

        let reversed = reverse_bits32(value) >> (32 - nbits);
        let ones = count_one_bits32(reversed);
        self.one_count += u64::from(ones);

        let remaining = 32 - self.num_local_bits;

        if nbits <= remaining {
            self.local_bits |= reversed << self.num_local_bits;
            self.num_local_bits += nbits;
            if self.num_local_bits == 32 {
                self.bits.push(self.local_bits);
                self.local_bits = 0;
                self.num_local_bits = 0;
            }
        } else {
            self.local_bits |= reversed << self.num_local_bits;
            self.bits.push(self.local_bits);
            self.local_bits = reversed >> remaining;
            self.num_local_bits = nbits - remaining;
        }
    }

    pub fn end_encoding(&mut self, target_buffer: &mut EncoderBuffer) {
        let total = (self.bits.len() as u64) * 32 + u64::from(self.num_local_bits);
        let zero_count = total - self.one_count;
        #[cfg(feature = "debug_logs")]
        {
            debug_log!(
                "DEBUG: RAnsBitEncoder bit_counts: [{}, {}]",
                zero_count,
                self.one_count
            );
        }
        let total = if total == 0 { 1 } else { total };

        let zero_prob_raw = ((zero_count as f64 / total as f64) * 256.0 + 0.5) as u32;
        let mut zero_prob = if zero_prob_raw < 255 {
            zero_prob_raw as u8
        } else {
            255
        };
        if zero_prob == 0 {
            zero_prob += 1;
        }

        let mut ans_coder = AnsCoder::new();
        ans_coder.write_init_with_capacity(ANS_L_BASE, self.bits.len() * 4 + 8);

        let steps = RabsStep::pair(u32::from(zero_prob));
        let mut state = ans_coder.state;

        // Encode remaining local bits
        for i in (0..self.num_local_bits).rev() {
            let bit = ((self.local_bits >> i) & 1) as usize;
            state = steps[bit].write(state, &mut ans_coder.buf);
        }

        // Encode stored bits
        for &val in self.bits.iter().rev() {
            for i in (0..32).rev() {
                let bit = ((val >> i) & 1) as usize;
                state = steps[bit].write(state, &mut ans_coder.buf);
            }
        }
        ans_coder.state = state;

        let size = ans_coder
            .write_end(false)
            .expect("ANS state should always be valid for bit encoding");

        target_buffer.encode_u8(zero_prob);
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitEncoder zero_prob: {}", zero_prob);
        }

        // Pre-2.2 stores the rANS payload size as a fixed u32; 2.2+ uses a varint.
        // The size prefix is read back the same way (see RAnsBitDecoder). Only fires
        // when the target buffer carries a pre-2.2 version (default 2.2 -> varint).
        let bitstream_version = target_buffer.bitstream_version();
        if cfg!(feature = "legacy_bitstream_encode")
            && bitstream_version != 0
            && bitstream_version < 0x0202
        {
            target_buffer.encode_u32(size as u32);
        } else {
            target_buffer.encode_varint(size as u64);
        }
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitEncoder size: {}", size);
        }

        let data = ans_coder.data();
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitEncoder data: {:?}", data);
        }
        target_buffer.encode_data(data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rabs_step_matches_division_for_all_probabilities() {
        // Every probability, over the whole state window the encoder keeps,
        // `[ANS_L_BASE, ANS_L_BASE * ANS_IO_BASE)`: its edges, each side of the
        // renormalization bound, and a prime stride through the rest.
        const WINDOW_END: u32 = ANS_L_BASE * ANS_IO_BASE;
        for p0 in 1..=255u8 {
            let p1 = ANS_P8_PRECISION - u32::from(p0);
            let steps = RabsStep::pair(u32::from(p0));
            for val in [false, true] {
                // The renormalization threshold `rabs_desc_write` applies,
                // derived here independently of `RabsStep::new`.
                let l_s = if val { p1 } else { u32::from(p0) };
                let bound = (ANS_L_BASE / ANS_P8_PRECISION) * ANS_IO_BASE * l_s;
                let edges = [
                    ANS_L_BASE,
                    ANS_L_BASE + 1,
                    bound.wrapping_sub(1),
                    bound,
                    bound + 1,
                    WINDOW_END - 1,
                ];
                let stride = (ANS_L_BASE..WINDOW_END).step_by(1021);
                for state in edges.into_iter().chain(stride) {
                    // `bound - 1` falls below the window when `l_s == 1`.
                    if !(ANS_L_BASE..WINDOW_END).contains(&state) {
                        continue;
                    }
                    let mut ref_coder = AnsCoder::new();
                    ref_coder.write_init(ANS_L_BASE);
                    ref_coder.state = state;
                    ref_coder.rabs_desc_write(val, p0);

                    let mut step_buf = Vec::new();
                    let next_state = steps[usize::from(val)].write(state, &mut step_buf);
                    assert_eq!(
                        next_state, ref_coder.state,
                        "p0={p0} val={val} state={state}"
                    );
                    assert_eq!(step_buf, ref_coder.buf, "p0={p0} val={val} state={state}");
                }
            }
        }
    }
}
