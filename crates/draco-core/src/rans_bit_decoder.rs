//! Binary (two-symbol) rANS decoder.
//!
//! [`RAnsBitDecoder`] decodes a stream of bits whose probability of being zero
//! was modeled by the encoder. Used for boolean side-channels such as crease
//! flags and EdgeBreaker symbols. Port of Draco's `rans_bit_decoder.h`.

use crate::ans::{AnsDecoder, ANS_L_BASE, ANS_P8_PRECISION};
use crate::decoder_buffer::DecoderBuffer;

pub struct RAnsBitDecoder<'a> {
    ans_decoder: AnsDecoder<'a>,
    /// `ANS_P8_PRECISION - prob_zero` (`1..=256`) while started, or `0` when
    /// inactive. Paired with [`AnsDecoder::inactive`], `0` makes every bit
    /// read `false` without a per-bit check that the decoder was started.
    prob_one: u32,
}

impl Default for RAnsBitDecoder<'_> {
    fn default() -> Self {
        Self {
            ans_decoder: AnsDecoder::inactive(),
            prob_one: 0,
        }
    }
}

impl<'a> RAnsBitDecoder<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_decoding(&mut self, source_buffer: &mut DecoderBuffer<'a>) -> bool {
        self.clear();

        // Read zero_prob
        let prob_zero = match source_buffer.decode::<u8>() {
            Ok(prob) => {
                #[cfg(feature = "debug_logs")]
                {
                    debug_log!("DEBUG: RAnsBitDecoder prob_zero: {}", prob);
                }
                prob
            }
            Err(_) => return false,
        };

        // Read size_in_bytes.
        // C++: v < 2.2 uses fixed u32, v >= 2.2 uses varint.
        let bitstream_version = source_buffer.bitstream_version();
        let size: u32 = if bitstream_version < 0x0202 {
            #[cfg(not(feature = "legacy_bitstream_decode"))]
            {
                return false;
            }
            #[cfg(feature = "legacy_bitstream_decode")]
            match source_buffer.decode::<u32>() {
                Ok(v) => v,
                Err(_) => return false,
            }
        } else {
            match source_buffer.decode_varint_u32() {
                Ok(v) => v,
                Err(_) => return false,
            }
        };
        #[cfg(feature = "debug_logs")]
        {
            debug_log!("DEBUG: RAnsBitDecoder size: {}", size);
        }

        if let Ok(slice) = source_buffer.decode_slice(size as usize) {
            #[cfg(feature = "debug_logs")]
            {
                debug_log!("DEBUG: RAnsBitDecoder slice: {:?}", slice);
            }
            let mut decoder = AnsDecoder::new(slice);
            // Binary rABS uses the 1..=3 byte final-state encoding (no 0xC0 tag).
            if decoder.read_init(ANS_L_BASE, false) {
                self.ans_decoder = decoder;
                self.prob_one = ANS_P8_PRECISION - u32::from(prob_zero);
                return true;
            }
        }

        false
    }

    /// Reads the next bit, answering `false` both for an encoded zero and for a
    /// decoder that was never started.
    ///
    /// Unlike [`DirectBitDecoder::decode_next_bit`] this cannot report reading
    /// past the encoded bits, and the difference is not an oversight. The
    /// obvious test -- the rABS state having fallen below `l_base` after
    /// renormalization, with no bytes left to refill it -- is not a fault
    /// signal: over this crate's own round-trip suite it holds on a large share
    /// of reads, every one of them in a stream this crate encoded and decoded
    /// back byte-exactly. The rABS tail legitimately draws
    /// from state alone. Upstream has no check here either.
    ///
    /// So over-reading an rANS stream has to be prevented by bounding the read
    /// count against something structural, which is what the callers do: the
    /// crease-edge flags against the corner count, the texture-coordinate
    /// orientations against the entry count, the EdgeBreaker seam bits against
    /// the decoded face count, the start-face and predictive bits against the
    /// symbol count. Every call site has been audited against this
    /// requirement; the per-site bounds are recorded under
    /// `rans-over-read-call-site-bounds` in `hardening_status.yaml`.
    ///
    /// [`DirectBitDecoder::decode_next_bit`]: crate::direct_bit_decoder::DirectBitDecoder::decode_next_bit
    #[inline]
    pub fn decode_next_bit(&mut self) -> bool {
        self.ans_decoder
            .rabs_desc_read_p1_default_lbase(self.prob_one)
    }

    #[inline]
    fn is_started(&self) -> bool {
        self.prob_one != 0
    }

    pub fn decode_least_significant_bits32(&mut self, nbits: i32, value: &mut u32) -> bool {
        if nbits <= 0 || nbits > 32 || !self.is_started() {
            return false;
        }

        // Match Draco C++: accumulate bits MSB-first. Keep `state`, `offset`,
        // `buf`, and `p` in local registers across all `nbits` iterations.
        debug_assert!(self.ans_decoder.l_base == ANS_L_BASE);
        let buf = self.ans_decoder.buf;
        let mut offset = self.ans_decoder.buf_offset;
        let mut state = self.ans_decoder.state;
        let p = self.prob_one;
        let mut acc = 0u32;

        for _ in 0..nbits {
            if let Some(&byte) = buf.get(offset.wrapping_sub(1)) {
                let need = state < ANS_L_BASE;
                let refilled = (state << 8) | u32::from(byte);
                state = if need { refilled } else { state };
                offset -= usize::from(need);
                if state < ANS_L_BASE {
                    self.ans_decoder.state = state;
                    self.ans_decoder.buf_offset = offset;
                    self.ans_decoder.read_normalize_cold();
                    state = self.ans_decoder.state;
                    offset = self.ans_decoder.buf_offset;
                }
            } else if state < ANS_L_BASE && offset > 0 {
                self.ans_decoder.state = state;
                self.ans_decoder.buf_offset = offset;
                self.ans_decoder.read_normalize_cold();
                state = self.ans_decoder.state;
                offset = self.ans_decoder.buf_offset;
            }

            let quot = state / ANS_P8_PRECISION;
            let rem = state % ANS_P8_PRECISION;
            let xn = quot * p;
            let val = rem < p;
            state = if val { xn + rem } else { state - xn - p };
            acc = (acc << 1) | u32::from(val);
        }

        self.ans_decoder.state = state;
        self.ans_decoder.buf_offset = offset;
        *value = acc;
        true
    }

    pub fn end_decoding(&mut self) {
        self.clear();
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_least_significant_bits32_rejects_invalid_bit_counts() {
        let mut decoder = RAnsBitDecoder::new();
        let mut value = 123;

        assert!(!decoder.decode_least_significant_bits32(0, &mut value));
        assert!(!decoder.decode_least_significant_bits32(33, &mut value));
        assert_eq!(value, 123);
    }

    #[test]
    fn decode_least_significant_bits32_rejects_unstarted_decoder() {
        let mut decoder = RAnsBitDecoder::new();
        let mut value = 123;

        assert!(!decoder.decode_next_bit());
        assert!(!decoder.decode_next_bit());
        assert!(!decoder.decode_least_significant_bits32(1, &mut value));
        assert_eq!(value, 123);
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn rans_bit_roundtrips_mixed_bit_and_word_writes_and_extremes() {
        use crate::encoder_buffer::EncoderBuffer;
        use crate::rans_bit_encoder::RAnsBitEncoder;

        // Include a word with set bits above `width` so masking of the low
        // `width` bits is exercised in both the encoder and the probability check.
        const MIXED_WORDS: &[(i32, u32)] = &[(13, 0xFFFF_1A5B), (32, 0xDEAD_BEEF)];
        for (pattern, words) in [
            (vec![], &[][..]),
            (vec![false; 100], &[][..]),
            (vec![true; 100], &[][..]),
            (
                (0..257).map(|i| (i * 37 + 11) % 5 < 2).collect(),
                MIXED_WORDS,
            ),
        ] {
            let mut enc = RAnsBitEncoder::new();
            enc.start_encoding();
            for &b in &pattern {
                enc.encode_bit(b);
            }
            for &(width, word) in words {
                enc.encode_least_significant_bits32(width as u32, word);
            }
            let mut buf = EncoderBuffer::new();
            enc.end_encoding(&mut buf);

            // The decoder reads back whatever probability the stream carries,
            // so the round trip alone cannot catch a miscounted one: check the
            // leading probability byte against zeros counted from the input.
            let (mut zeros, mut total) = (pattern.iter().filter(|&&b| !b).count(), pattern.len());
            for &(width, word) in words {
                let mask = if width == 32 {
                    u32::MAX
                } else {
                    (1u32 << width) - 1
                };
                zeros += width as usize - (word & mask).count_ones() as usize;
                total += width as usize;
            }
            let expected = (zeros as f64 / total.max(1) as f64 * 256.0 + 0.5) as u32;
            assert_eq!(u32::from(buf.data()[0]), expected.clamp(1, 255));

            let mut dec = RAnsBitDecoder::new();
            let mut dec_buf = DecoderBuffer::new(buf.data());
            assert!(dec.start_decoding(&mut dec_buf));
            for &expected in &pattern {
                assert_eq!(dec.decode_next_bit(), expected);
            }
            for &(width, expected_raw) in words {
                let mask = if width == 32 {
                    u32::MAX
                } else {
                    (1u32 << width) - 1
                };
                let mut word = 0;
                assert!(dec.decode_least_significant_bits32(width, &mut word));
                assert_eq!(word, expected_raw & mask);
            }
            dec.end_decoding();
            assert!(!dec.decode_next_bit());
            let mut dummy = 7u32;
            assert!(!dec.decode_least_significant_bits32(1, &mut dummy));
            assert_eq!(dummy, 7);
        }
    }

    /// Differential test: the register-local `decode_least_significant_bits32`
    /// loop must match bit-by-bit `decode_next_bit` in value, final state, and
    /// buffer offset across representative widths and probabilities, buffer
    /// offsets (including `offset > buf.len()`), and boundary states.
    #[test]
    fn decode_least_significant_bits32_matches_bit_by_bit() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        let mut buf = [0u8; 64];
        for b in &mut buf {
            *b = next() as u8;
        }

        let bit_by_bit = |dec: &mut RAnsBitDecoder<'_>, nbits: i32| -> u32 {
            let mut acc = 0u32;
            for _ in 0..nbits {
                acc = (acc << 1) | u32::from(dec.decode_next_bit());
            }
            acc
        };

        for &offset in &[0usize, 1, 2, 16, 32, 64, 65] {
            for &prob_one in &[1u32, 2, 127, 128, 255, 256] {
                for &init_state in &[0u32, 15, 16, 4095, 4096, 4096 * 255, 4096 * 256 - 1] {
                    for nbits in [1i32, 2, 7, 16, 31, 32] {
                        let make = || RAnsBitDecoder {
                            ans_decoder: AnsDecoder {
                                buf: &buf,
                                buf_offset: offset,
                                state: init_state,
                                l_base: ANS_L_BASE,
                            },
                            prob_one,
                        };
                        let mut fast = make();
                        let mut slow = make();

                        let mut fast_val = 0xDEAD_BEEF;
                        assert!(fast.decode_least_significant_bits32(nbits, &mut fast_val));
                        let slow_val = bit_by_bit(&mut slow, nbits);

                        assert_eq!(
                            (fast_val, fast.ans_decoder.state, fast.ans_decoder.buf_offset),
                            (slow_val, slow.ans_decoder.state, slow.ans_decoder.buf_offset),
                            "offset={offset} prob_one={prob_one} init_state={init_state} nbits={nbits}"
                        );
                    }
                }
            }
        }
    }
}
