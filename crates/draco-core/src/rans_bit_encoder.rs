//! Binary (two-symbol) rANS encoder.
//!
//! [`RAnsBitEncoder`] is the encode-side counterpart of `RAnsBitDecoder`: it
//! buffers boolean bits, estimates the zero probability, and rANS-encodes them.
//! Port of Draco's `rans_bit_encoder.h`.

use crate::ans::{AnsCoder, ReciprocalStep, ANS_IO_BASE, ANS_L_BASE, ANS_P8_PRECISION};
use crate::bit_utils::{count_one_bits32, reverse_bits32};
use crate::encoder_buffer::EncoderBuffer;

/// One binary rABS encode step: the shared reciprocal step plus the rABS
/// renormalization bound. The rABS state stays below
/// `ANS_L_BASE * ANS_IO_BASE = 2^20`, inside the `state < 2^31` range where
/// [`ReciprocalStep`] is exact.
#[derive(Clone, Copy)]
struct RabsStep(ReciprocalStep);

impl RabsStep {
    /// The steps for a zero bit and a one bit at zero probability `p0`,
    /// indexed by the bit.
    #[inline]
    fn pair(p0: u32) -> [Self; 2] {
        let p1 = ANS_P8_PRECISION - p0;
        let bound = |prob: u32| (ANS_L_BASE / ANS_P8_PRECISION) * ANS_IO_BASE * prob;
        [
            Self(ReciprocalStep::new(p0, ANS_P8_PRECISION, bound(p0), p1)),
            Self(ReciprocalStep::new(p1, ANS_P8_PRECISION, bound(p1), 0)),
        ]
    }

    #[inline(always)]
    fn write(self, state: u32, buf: &mut Vec<u8>) -> u32 {
        let mut s = state;
        if s >= self.0.renorm_bound {
            buf.push((s & 0xFF) as u8);
            s >>= 8;
        }
        self.0.advance_state(s)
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
        let mut scratch = Vec::new();
        self.end_encoding_with_scratch(target_buffer, &mut scratch);
    }

    /// Same as [`Self::end_encoding`], reusing `scratch` as the rANS byte
    /// buffer so multi-stream callers (`FoldedBit32Encoder`) share one buffer
    /// across all 33 streams and release it immediately afterward.
    pub(crate) fn end_encoding_with_scratch(
        &mut self,
        target_buffer: &mut EncoderBuffer,
        scratch: &mut Vec<u8>,
    ) {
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

        // Size the rANS scratch buffer from the binary entropy of `zero_prob`
        // (with 5% + 32 B headroom to avoid mid-stream reallocs on typical
        // streams) rather than the raw uncompressed bit count: a heavily
        // skewed stream reserves tens of KiB instead of megabytes. It is an
        // estimate, not a bound -- a stream that codes larger grows the
        // buffer as it goes.
        let p0 = f64::from(zero_prob) / 256.0;
        let entropy_bits = -(p0 * p0.log2() + (1.0 - p0) * (1.0 - p0).log2());
        let estimated_bytes =
            ((total as f64 * entropy_bits / 8.0 * 1.05).ceil() as usize).saturating_add(32);

        let mut ans_coder = AnsCoder::new();
        ans_coder.buf = std::mem::take(scratch);
        ans_coder.buf.clear();
        ans_coder.buf.reserve(estimated_bytes);
        ans_coder.state = ANS_L_BASE;
        ans_coder.l_base = ANS_L_BASE;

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
        *scratch = ans_coder.buf;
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
