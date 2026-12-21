//! Binary (two-symbol) rANS encoder.
//!
//! [`RAnsBitEncoder`] is the encode-side counterpart of `RAnsBitDecoder`: it
//! buffers boolean bits, estimates the zero probability, and rANS-encodes them.
//! Port of Draco's `rans_bit_encoder.h`.

use crate::ans::{AnsCoder, ReciprocalStep, ANS_IO_BASE, ANS_L_BASE, ANS_P8_PRECISION};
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
    bits: Vec<u32>,
    /// MSB-first bit accumulator holding the most recent `num_local_bits`
    /// (`0..=31`) in its lowest bit positions, with all higher bits zero.
    /// Keeping the accumulator MSB-first lets `encode_bit` shift by a constant
    /// 1 and lets `encode_least_significant_bits32` append without bit-reversal.
    local_bits: u64,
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
        self.bits.clear();
        self.local_bits = 0;
        self.num_local_bits = 0;
    }

    #[inline]
    pub fn encode_bit(&mut self, bit: bool) {
        self.local_bits = (self.local_bits << 1) | u64::from(bit);
        self.num_local_bits += 1;

        if self.num_local_bits == 32 {
            self.bits.push(self.local_bits as u32);
            self.num_local_bits = 0;
            self.local_bits = 0;
        }
    }

    #[inline]
    pub fn encode_least_significant_bits32(&mut self, nbits: u32, value: u32) {
        assert!(nbits <= 32);
        assert!(nbits > 0);

        let mask = u32::MAX >> (32 - nbits);
        self.local_bits = (self.local_bits << nbits) | u64::from(value & mask);
        self.num_local_bits += nbits;
        if self.num_local_bits >= 32 {
            self.num_local_bits -= 32;
            self.bits
                .push((self.local_bits >> self.num_local_bits) as u32);
            self.local_bits &= (1u64 << self.num_local_bits) - 1;
        }
    }

    pub fn end_encoding(&mut self, target_buffer: &mut EncoderBuffer) {
        let mut scratch = Vec::new();
        self.end_encoding_with_scratch(target_buffer, &mut scratch);
    }

    /// Same as [`Self::end_encoding`], reusing `scratch` as the rANS byte
    /// buffer so multi-stream callers (`FoldedBit32Encoder`) reuse one
    /// allocation across streams and release it as soon as they finish.
    pub(crate) fn end_encoding_with_scratch(
        &mut self,
        target_buffer: &mut EncoderBuffer,
        scratch: &mut Vec<u8>,
    ) {
        let mut prepared = self.prepare_encoding(scratch);
        let mut state = prepared.ans.state;
        for &val in self.bits.iter().rev() {
            state = Self::encode_word(val, &prepared.steps, state, &mut prepared.ans.buf);
        }
        prepared.ans.state = state;
        prepared.finish(target_buffer, scratch);
    }

    /// Encodes two independent `RAnsBitEncoder` streams in lockstep so the CPU
    /// can overlap their serial rANS state dependency chains, then emits both
    /// streams to `target_buffer` in exact `(a, b)` order.
    pub(crate) fn end_encoding_pair_with_scratch(
        a: &mut Self,
        b: &mut Self,
        target_buffer: &mut EncoderBuffer,
        scratch_a: &mut Vec<u8>,
        scratch_b: &mut Vec<u8>,
    ) {
        // Folded integers leave all planes above the widest value empty.
        // Each empty plane has p0 clamped to 1, a one-byte payload and
        // final state ANS_L_BASE (stored as zero). Older streams use a
        // fixed-width size prefix and go through the ordinary writer.
        if a.bits.is_empty()
            && b.bits.is_empty()
            && a.num_local_bits == 0
            && b.num_local_bits == 0
            && target_buffer.bitstream_version() >= 0x0202
        {
            target_buffer.encode_data(&[1, 1, 0, 1, 1, 0]);
            return;
        }
        let mut pa = a.prepare_encoding(scratch_a);
        let mut pb = b.prepare_encoding(scratch_b);

        let common = a.bits.len().min(b.bits.len());
        let a_rem = a.bits.len() - common;
        let b_rem = b.bits.len() - common;

        let mut sa = pa.ans.state;
        let mut sb = pb.ans.state;
        for (&val_a, &val_b) in a.bits[a_rem..]
            .iter()
            .rev()
            .zip(b.bits[b_rem..].iter().rev())
        {
            let mut wa = val_a;
            let mut wb = val_b;
            for _ in 0..32 {
                let ba = (wa & 1) as usize;
                let bb = (wb & 1) as usize;
                wa >>= 1;
                wb >>= 1;
                sa = pa.steps[ba].write(sa, &mut pa.ans.buf);
                sb = pb.steps[bb].write(sb, &mut pb.ans.buf);
            }
        }
        for &val in a.bits[..a_rem].iter().rev() {
            sa = Self::encode_word(val, &pa.steps, sa, &mut pa.ans.buf);
        }
        for &val in b.bits[..b_rem].iter().rev() {
            sb = Self::encode_word(val, &pb.steps, sb, &mut pb.ans.buf);
        }
        pa.ans.state = sa;
        pb.ans.state = sb;

        pa.finish(target_buffer, scratch_a);
        pb.finish(target_buffer, scratch_b);
    }

    #[inline(always)]
    fn encode_word(val: u32, steps: &[RabsStep; 2], mut state: u32, buf: &mut Vec<u8>) -> u32 {
        let mut w = val;
        for _ in 0..32 {
            let bit = (w & 1) as usize;
            w >>= 1;
            state = steps[bit].write(state, buf);
        }
        state
    }

    fn prepare_encoding(&self, scratch: &mut Vec<u8>) -> PreparedRansBitStream {
        let total = (self.bits.len() as u64) * 32 + u64::from(self.num_local_bits);
        let one_count: u64 = self
            .bits
            .iter()
            .map(|&w| u64::from(w.count_ones()))
            .sum::<u64>()
            + u64::from(self.local_bits.count_ones());
        let zero_count = total - one_count;
        #[cfg(feature = "debug_logs")]
        {
            debug_log!(
                "DEBUG: RAnsBitEncoder bit_counts: [{}, {}]",
                zero_count,
                one_count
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

        let mut ans = AnsCoder::new();
        ans.buf = std::mem::take(scratch);
        ans.buf.clear();
        ans.buf.reserve(estimated_bytes);
        ans.state = ANS_L_BASE;
        ans.l_base = ANS_L_BASE;

        let steps = RabsStep::pair(u32::from(zero_prob));
        let mut state = ans.state;

        // Encode remaining local bits (newest bit is at bit 0).
        let mut rem = self.local_bits;
        for _ in 0..self.num_local_bits {
            let bit = (rem & 1) as usize;
            rem >>= 1;
            state = steps[bit].write(state, &mut ans.buf);
        }
        ans.state = state;

        PreparedRansBitStream {
            zero_prob,
            steps,
            ans,
        }
    }
}

struct PreparedRansBitStream {
    zero_prob: u8,
    steps: [RabsStep; 2],
    ans: AnsCoder,
}

impl PreparedRansBitStream {
    fn finish(mut self, target_buffer: &mut EncoderBuffer, scratch: &mut Vec<u8>) {
        let size = self
            .ans
            .write_end(false)
            .expect("ANS state should always be valid for bit encoding");

        target_buffer.encode_u8(self.zero_prob);
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitEncoder zero_prob: {}", self.zero_prob);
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

        let data = self.ans.data();
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitEncoder data: {:?}", data);
        }
        target_buffer.encode_data(data);
        *scratch = self.ans.buf;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skewed pseudo-random bit sequence, so `zero_prob` is not 128.
    fn bits(n: usize, seed: u32) -> Vec<bool> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (x >> 29) == 0
            })
            .collect()
    }

    fn encoder_with(bits: &[bool]) -> RAnsBitEncoder {
        let mut enc = RAnsBitEncoder::new();
        enc.start_encoding();
        for &b in bits {
            enc.encode_bit(b);
        }
        enc
    }

    #[test]
    fn least_significant_bits_append_most_significant_first() {
        let widths = [1u32, 7, 32, 5, 31, 13, 32, 2];
        let mut by_value = RAnsBitEncoder::new();
        by_value.start_encoding();
        let mut by_bit = Vec::new();
        for (i, &nbits) in widths.iter().enumerate() {
            let value = 0x9E37_79B9u32.rotate_left(i as u32 * 5) | 0x8000_0000;
            by_value.encode_least_significant_bits32(nbits, value);
            by_bit.extend((0..nbits).rev().map(|k| (value >> k) & 1 != 0));
        }
        let mut expected = EncoderBuffer::new();
        encoder_with(&by_bit).end_encoding(&mut expected);
        let mut actual = EncoderBuffer::new();
        by_value.end_encoding(&mut actual);
        assert_eq!(actual.data(), expected.data());
    }

    #[test]
    fn pair_encoding_matches_two_single_encodings() {
        // Unequal lengths both ways round and partial last words: the lockstep
        // loop has to align the two streams at their ends.
        for (na, nb) in [
            (0, 0),
            (0, 1),
            (32, 0),
            (5, 200),
            (200, 5),
            (96, 96),
            (1000, 37),
        ] {
            let (a, b) = (bits(na, 1), bits(nb, 2));
            for minor in [1, 2, 3] {
                let mut expected = EncoderBuffer::new();
                expected.set_version(2, minor);
                encoder_with(&a).end_encoding(&mut expected);
                encoder_with(&b).end_encoding(&mut expected);

                let mut actual = EncoderBuffer::new();
                actual.set_version(2, minor);
                RAnsBitEncoder::end_encoding_pair_with_scratch(
                    &mut encoder_with(&a),
                    &mut encoder_with(&b),
                    &mut actual,
                    &mut Vec::new(),
                    &mut Vec::new(),
                );
                assert_eq!(actual.data(), expected.data(), "2.{minor} na={na} nb={nb}");
            }
        }
    }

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
