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
    pub fn decode_next_bit(&mut self) -> bool {
        self.ans_decoder.rabs_desc_read_p1(self.prob_one)
    }

    #[inline]
    fn is_started(&self) -> bool {
        self.prob_one != 0
    }

    pub fn decode_least_significant_bits32(&mut self, nbits: i32, value: &mut u32) -> bool {
        if nbits <= 0 || nbits > 32 || !self.is_started() {
            return false;
        }

        // Match Draco C++: accumulate bits MSB-first.
        *value = 0;
        for _ in 0..nbits {
            let bit = self.decode_next_bit();
            *value = (*value << 1) + (bit as u32);
        }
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
}
