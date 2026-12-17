//! Uncompressed (direct) bit decoder.
//!
//! [`DirectBitDecoder`] reads raw, non-entropy-coded bits packed into 32-bit
//! words. Used where Draco stores values verbatim rather than rANS-coded. Port
//! of Draco's `direct_bit_decoder.h`.

use crate::decoder_buffer::DecoderBuffer;

#[derive(Default)]
pub struct DirectBitDecoder {
    bits: Vec<u32>,
    pos: usize,
    num_used_bits: u32,
}

impl DirectBitDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.bits.clear();
        self.pos = 0;
        self.num_used_bits = 0;
    }

    pub fn start_decoding<'a>(&mut self, source_buffer: &mut DecoderBuffer<'a>) -> bool {
        self.clear();
        let size_in_bytes = match source_buffer.decode_u32() {
            Ok(v) => v,
            Err(_) => return false,
        };

        if size_in_bytes == 0 || (size_in_bytes & 0x3) != 0 {
            return false;
        }
        let num_words = (size_in_bytes / 4) as usize;
        let Ok(bytes) = source_buffer.decode_slice(size_in_bytes as usize) else {
            return false;
        };
        self.bits.reserve(num_words);
        self.bits.extend(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&chunk| u32::from_le_bytes(chunk)),
        );
        self.pos = 0;
        self.num_used_bits = 0;
        true
    }

    /// Reads the next bit, or `None` once the buffer is spent.
    ///
    /// Returned an unqualified `bool` through 1.x, so a caller reading past the
    /// end got a zero bit and no way to tell it apart from an encoded zero --
    /// and the loops that drive these reads take their counts from the same
    /// stream. Here exhaustion is exact: the bits live in a `Vec<u32>` filled
    /// by `start_decoding`, and `pos` past its end is the whole condition.
    ///
    /// Its rANS sibling cannot answer the same question; see
    /// [`RAnsBitDecoder::decode_next_bit`].
    ///
    /// [`RAnsBitDecoder::decode_next_bit`]: crate::rans_bit_decoder::RAnsBitDecoder::decode_next_bit
    #[inline]
    pub fn decode_next_bit(&mut self) -> Option<bool> {
        let word = *self.bits.get(self.pos)?;
        let bit = ((word << self.num_used_bits) >> 31) != 0;
        self.consume(1);
        Some(bit)
    }

    /// Moves the cursor past `nbits <= 32` bits the caller has read.
    #[inline(always)]
    fn consume(&mut self, nbits: u32) {
        let used = self.num_used_bits + nbits;
        self.pos += (used >> 5) as usize;
        self.num_used_bits = used & 31;
    }

    /// Loads the next `width` (`1..=32`) bits left-aligned at the top of a `u64`
    /// window, returning `None` if fewer than `width` bits remain.
    #[inline(always)]
    fn peek_window_64(&self, width: u32) -> Option<u64> {
        match self.bits.get(self.pos..) {
            Some([word_l, word_r, ..]) => {
                Some(((u64::from(*word_l) << 32) | u64::from(*word_r)) << self.num_used_bits)
            }
            Some([word]) => {
                if width > 32 - self.num_used_bits {
                    return None;
                }
                Some(u64::from(*word) << (32 + self.num_used_bits))
            }
            _ => None,
        }
    }

    #[inline]
    pub fn decode_least_significant_bits32(&mut self, nbits: u32, value: &mut u32) -> bool {
        if nbits == 0 || nbits > 32 {
            return false;
        }
        let Some(window) = self.peek_window_64(nbits) else {
            return false;
        };
        *value = (window >> (64 - nbits)) as u32;
        self.consume(nbits);
        true
    }

    /// Reads `count` leaf points of `DIM` rotated bit fields (total width
    /// `1..=32`) using precomputed `(shift, mask)` tables and a local bit
    /// cursor, ORing each component with `base` and appending to `out`.
    #[inline]
    pub(crate) fn decode_leaf_rotated_32<const DIM: usize>(
        &mut self,
        count: u32,
        start_axis: usize,
        nbits: &[u32; DIM],
        total_bits: u32,
        base: &[u32; DIM],
        out: &mut Vec<u32>,
    ) -> bool {
        if total_bits == 0 || total_bits > 32 || start_axis >= DIM {
            return false;
        }
        self.decode_leaf_rotated_with::<DIM, false>(count, start_axis, nbits, total_bits, base, out)
    }

    /// Reads `count` leaf points of `DIM` rotated bit fields (total width
    /// `33..=64`) using precomputed `(shift, mask)` tables and a local bit
    /// cursor, ORing each component with `base` and appending to `out`.
    #[inline]
    pub(crate) fn decode_leaf_rotated_64<const DIM: usize>(
        &mut self,
        count: u32,
        start_axis: usize,
        nbits: &[u32; DIM],
        total_bits: u32,
        base: &[u32; DIM],
        out: &mut Vec<u32>,
    ) -> bool {
        if total_bits <= 32
            || total_bits > 64
            || start_axis >= DIM
            || nbits.iter().any(|&nb| nb > 32)
        {
            return false;
        }
        self.decode_leaf_rotated_with::<DIM, true>(count, start_axis, nbits, total_bits, base, out)
    }

    /// The body of [`Self::decode_leaf_rotated_32`] (`WIDE = false`, one or two
    /// words per point) and [`Self::decode_leaf_rotated_64`] (`WIDE = true`,
    /// two or three).
    ///
    /// `total_bits` must equal `nbits.iter().sum::<u32>()`. Callers
    /// (`DynamicIntegerPointsKdTreeDecoder::decode_leaf_fixed`) compute each
    /// `nbits[j] = bit_length - levels[j]` with `bit_length <= 32` and sum
    /// them, so no field is wider than 32 bits without a per-field check on
    /// the 32-bit path; the 64-bit entry checks it, as its sum alone does not.
    ///
    /// Returns `false` when the stream runs out mid-leaf. The points read
    /// before that stay in `out`, and the cursor stays after them.
    #[inline(always)]
    fn decode_leaf_rotated_with<const DIM: usize, const WIDE: bool>(
        &mut self,
        count: u32,
        start_axis: usize,
        nbits: &[u32; DIM],
        total_bits: u32,
        base: &[u32; DIM],
        out: &mut Vec<u32>,
    ) -> bool {
        debug_assert_eq!(nbits.iter().sum::<u32>(), total_bits);

        let mut shifts = [0u32; DIM];
        let mut masks = [0u32; DIM];
        let mut top = 64u32;
        let mut j = start_axis;
        for _ in 0..DIM {
            let nb = nbits[j];
            // `sum(nbits) == total_bits <= 64`, so `top` stays in `0..=64`:
            // when `nb > 0`, `top` is in `0..=63` (`top & 63 == top`); when
            // `nb == 0`, `masks[j] == 0` and `top & 63` keeps the shift < 64.
            top -= nb;
            shifts[j] = top & 63;
            masks[j] = ((1u64 << nb) - 1) as u32;
            j = if j + 1 == DIM { 0 } else { j + 1 };
        }

        let bits = self.bits.as_slice();
        let mut pos = self.pos;
        let mut used = self.num_used_bits;
        for _ in 0..count {
            let acc = if !WIDE {
                match bits.get(pos..) {
                    Some([word_l, word_r, ..]) => {
                        ((u64::from(*word_l) << 32) | u64::from(*word_r)) << used
                    }
                    Some([word]) => {
                        if total_bits > 32 - used {
                            self.pos = pos;
                            self.num_used_bits = used;
                            return false;
                        }
                        u64::from(*word) << (32 + used)
                    }
                    _ => {
                        self.pos = pos;
                        self.num_used_bits = used;
                        return false;
                    }
                }
            } else if used + total_bits <= 64 {
                let Some([w0, w1, ..]) = bits.get(pos..) else {
                    self.pos = pos;
                    self.num_used_bits = used;
                    return false;
                };
                ((u64::from(*w0) << 32) | u64::from(*w1)) << used
            } else {
                let Some([w0, w1, w2, ..]) = bits.get(pos..) else {
                    self.pos = pos;
                    self.num_used_bits = used;
                    return false;
                };
                (((u64::from(*w0) << 32) | u64::from(*w1)) << used)
                    | (u64::from(*w2) >> (32 - used))
            };
            let next_used = used + total_bits;
            pos += (next_used >> 5) as usize;
            used = next_used & 31;

            let mut pt = *base;
            for k in 0..DIM {
                pt[k] |= ((acc >> shifts[k]) as u32) & masks[k];
            }
            out.extend_from_slice(&pt);
        }
        self.pos = pos;
        self.num_used_bits = used;
        true
    }

    #[inline(always)]
    pub(crate) fn batch_read(
        &mut self,
        f: impl FnOnce(&mut DirectBitReadBatch<'_>) -> bool,
    ) -> bool {
        let mut b = DirectBitReadBatch {
            bits: self.bits.as_slice(),
            pos: self.pos,
            used: self.num_used_bits,
        };
        let ok = f(&mut b);
        self.pos = b.pos;
        self.num_used_bits = b.used;
        ok
    }

    pub fn end_decoding(&mut self) {
        self.bits.clear();
        self.bits.shrink_to_fit();
        self.pos = 0;
        self.num_used_bits = 0;
    }
}

pub(crate) struct DirectBitReadBatch<'a> {
    bits: &'a [u32],
    pos: usize,
    used: u32,
}

impl DirectBitReadBatch<'_> {
    #[inline(always)]
    pub(crate) fn read_bits(&mut self, nbits: u32, value: &mut u32) -> bool {
        debug_assert!(nbits > 0 && nbits <= 32);
        let window = match self.bits.get(self.pos..) {
            Some([word_l, word_r, ..]) => {
                ((u64::from(*word_l) << 32) | u64::from(*word_r)) << self.used
            }
            Some([word]) => {
                if nbits > 32 - self.used {
                    return false;
                }
                u64::from(*word) << (32 + self.used)
            }
            _ => return false,
        };
        *value = (window >> (64 - nbits)) as u32;
        let next_used = self.used + nbits;
        self.pos += (next_used >> 5) as usize;
        self.used = next_used & 31;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_least_significant_bits32_rejects_invalid_bit_counts() {
        let mut decoder = DirectBitDecoder::new();
        decoder.bits.push(0xffff_ffff);
        let mut value = 123;

        assert!(!decoder.decode_least_significant_bits32(0, &mut value));
        assert!(!decoder.decode_least_significant_bits32(33, &mut value));
        assert_eq!(value, 123);
    }

    #[test]
    fn decode_least_significant_bits32_rejects_missing_second_word() {
        let mut decoder = DirectBitDecoder::new();
        decoder.bits.push(0xffff_ffff);
        decoder.num_used_bits = 31;
        let mut value = 0;

        assert!(!decoder.decode_least_significant_bits32(2, &mut value));
    }

    /// `end_decoding` gives the words back: a decoder kept for the next stream
    /// holds none of the last one's storage, and a read after the end is
    /// refused like any read past the last bit.
    #[test]
    fn end_decoding_releases_the_stream() {
        let mut decoder = DirectBitDecoder::new();
        decoder.bits.extend_from_slice(&[0xffff_ffff; 4]);
        assert_eq!(decoder.decode_next_bit(), Some(true));

        decoder.end_decoding();

        assert_eq!(decoder.bits.capacity(), 0);
        assert_eq!(decoder.decode_next_bit(), None);
        let mut value = 7;
        assert!(!decoder.decode_least_significant_bits32(1, &mut value));
        assert_eq!(value, 7);
    }

    /// A read past the last bit is `None`, not a zero bit.
    ///
    /// This returned `false` through 1.x, which a caller could not tell from an
    /// encoded zero -- and the loops driving these reads take their counts from
    /// the same stream, so a count that overshoots read zeros forever.
    #[test]
    fn a_read_past_the_last_bit_is_not_a_zero_bit() {
        let mut decoder = DirectBitDecoder::new();
        decoder.bits.push(0x8000_0000); // one set bit, then 31 zeros

        assert_eq!(decoder.decode_next_bit(), Some(true));
        for _ in 1..32 {
            assert_eq!(decoder.decode_next_bit(), Some(false));
        }
        assert_eq!(
            decoder.decode_next_bit(),
            None,
            "the 33rd bit is past the only word"
        );
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn direct_bit_roundtrips_word_crossings_and_high_bit_masking() {
        use crate::direct_bit_encoder::DirectBitEncoder;
        use crate::encoder_buffer::EncoderBuffer;

        let inputs = [
            (1u32, 0xffff_ffffu32),
            (7, 0xdead_beef),
            (17, 0xabcd_ef01),
            (31, 0x8000_0001),
            (32, 0x1234_5678),
            (5, 0xffff_ffe5),
            (29, 0x7654_3210),
        ];

        let mut enc = DirectBitEncoder::new();
        enc.start_encoding();
        enc.encode_bit(true);
        for &(nbits, val) in &inputs {
            enc.encode_least_significant_bits32(nbits, val);
        }
        enc.encode_bit(false);
        let mut enc_buf = EncoderBuffer::new();
        enc.end_encoding(&mut enc_buf);

        let mut dec = DirectBitDecoder::new();
        let mut dec_buf = DecoderBuffer::new(enc_buf.data());
        assert!(dec.start_decoding(&mut dec_buf));
        assert_eq!(dec.decode_next_bit(), Some(true));
        for &(nbits, val) in &inputs {
            let mut got = 0u32;
            assert!(dec.decode_least_significant_bits32(nbits, &mut got));
            let mask = if nbits == 32 {
                u32::MAX
            } else {
                (1u32 << nbits) - 1
            };
            assert_eq!(got, val & mask, "nbits={nbits}");
        }
        assert_eq!(dec.decode_next_bit(), Some(false));
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn direct_bit_roundtrips_all_bit_offsets_and_widths() {
        use crate::direct_bit_encoder::DirectBitEncoder;
        use crate::encoder_buffer::EncoderBuffer;

        for offset in 0u32..32 {
            for width in 1u32..=32 {
                let mut enc = DirectBitEncoder::new();
                enc.start_encoding();
                for i in 0..offset {
                    enc.encode_bit((i & 1) != 0);
                }
                let raw = 0xA5A5_5A5Au32 ^ (offset.wrapping_mul(0x9E37_79B9) + width);
                enc.encode_least_significant_bits32(width, raw);
                enc.encode_bit(true);
                enc.encode_bit(false);

                let mut enc_buf = EncoderBuffer::new();
                enc.end_encoding(&mut enc_buf);

                let mut dec = DirectBitDecoder::new();
                let mut dec_buf = DecoderBuffer::new(enc_buf.data());
                assert!(dec.start_decoding(&mut dec_buf));
                for i in 0..offset {
                    assert_eq!(
                        dec.decode_next_bit(),
                        Some((i & 1) != 0),
                        "offset={offset} width={width} bit={i}"
                    );
                }
                let mut got = 0u32;
                assert!(
                    dec.decode_least_significant_bits32(width, &mut got),
                    "offset={offset} width={width}"
                );
                let mask = if width == 32 {
                    u32::MAX
                } else {
                    (1u32 << width) - 1
                };
                assert_eq!(got, raw & mask, "offset={offset} width={width}");
                assert_eq!(dec.decode_next_bit(), Some(true));
                assert_eq!(dec.decode_next_bit(), Some(false));
            }
        }
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn decode_leaf_rotated_32_matches_sequential_reads_and_validates_bounds() {
        use crate::direct_bit_encoder::DirectBitEncoder;
        use crate::encoder_buffer::EncoderBuffer;

        for start_axis in 0..4usize {
            for offset in [0u32, 7, 19, 31] {
                let nbits = [8u32, 0, 13, 11]; // sum == 32
                let base = [0x100u32, 0x42, 0x2000, 0x800];
                let pts = [[0xA5u32, 0, 0x1B39, 0x5E7], [0x3Cu32, 0, 0x0A12, 0x711]];

                let mut enc = DirectBitEncoder::new();
                enc.start_encoding();
                for i in 0..offset {
                    enc.encode_bit((i & 1) != 0);
                }
                for vals in &pts {
                    let mut j = start_axis;
                    for _ in 0..4 {
                        if nbits[j] != 0 {
                            enc.encode_least_significant_bits32(nbits[j], vals[j]);
                        }
                        j = (j + 1) % 4;
                    }
                }
                enc.encode_bit(true);

                let mut enc_buf = EncoderBuffer::new();
                enc.end_encoding(&mut enc_buf);

                let mut dec = DirectBitDecoder::new();
                let mut dec_buf = DecoderBuffer::new(enc_buf.data());
                assert!(dec.start_decoding(&mut dec_buf));
                for i in 0..offset {
                    assert_eq!(dec.decode_next_bit(), Some((i & 1) != 0));
                }
                let mut out = Vec::new();
                assert!(dec.decode_leaf_rotated_32(2, start_axis, &nbits, 32, &base, &mut out));
                let expected: Vec<u32> = pts
                    .iter()
                    .flat_map(|v| (0..4).map(move |k| v[k] | base[k]))
                    .collect();
                assert_eq!(out, expected, "start_axis={start_axis} offset={offset}");
                assert_eq!(dec.decode_next_bit(), Some(true));
            }
        }

        // Single-word tail exact fit, cursor preservation on rejection, re-read
        // after error, and single 32-bit component reads (aligned & cross-word).
        let mut dec = DirectBitDecoder::new();
        let mut out = Vec::new();
        let zero = [0u32; 3];
        assert!(!dec.decode_leaf_rotated_32(1, 0, &[1, 0, 0], 1, &zero, &mut out));
        assert_eq!((dec.pos, dec.num_used_bits), (0, 0));

        dec.bits.push(0xABCD_1234);
        assert!(!dec.decode_leaf_rotated_32(1, 0, &[8, 8, 17], 33, &zero, &mut out));
        assert!(!dec.decode_leaf_rotated_32(1, 3, &[8, 8, 8], 24, &zero, &mut out));
        assert!(!dec.decode_leaf_rotated_32(1, 0, &[0, 0, 0], 0, &zero, &mut out));
        assert_eq!((dec.pos, dec.num_used_bits), (0, 0));

        assert!(dec.decode_leaf_rotated_32(1, 1, &[0, 8, 8], 16, &zero, &mut out));
        assert_eq!(out, [0, 0xAB, 0xCD]);
        assert_eq!((dec.pos, dec.num_used_bits), (0, 16));

        // Overflow preserves cursor so a valid exact-tail read still succeeds.
        out.clear();
        assert!(!dec.decode_leaf_rotated_32(1, 0, &[8, 8, 1], 17, &zero, &mut out));
        assert_eq!((dec.pos, dec.num_used_bits), (0, 16));
        assert!(out.is_empty());
        assert!(dec.decode_leaf_rotated_32(1, 2, &[0, 0, 16], 16, &zero, &mut out));
        assert_eq!(out, [0, 0, 0x1234]);
        assert_eq!((dec.pos, dec.num_used_bits), (1, 0));
        assert!(!dec.decode_leaf_rotated_32(1, 0, &[1, 0, 0], 1, &zero, &mut out));
        assert_eq!((dec.pos, dec.num_used_bits), (1, 0));

        // Second point fails on truncation while leaving first point's cursor intact.
        let mut dec2 = DirectBitDecoder::new();
        dec2.bits.push(0xABCD_0000);
        out.clear();
        assert!(!dec2.decode_leaf_rotated_32(2, 0, &[12, 12, 0], 24, &zero, &mut out));
        assert_eq!(out, [0xABC, 0xD00, 0]);
        assert_eq!((dec2.pos, dec2.num_used_bits), (0, 24));

        let mut dec32 = DirectBitDecoder::new();
        dec32
            .bits
            .extend_from_slice(&[0xDEAD_BEEF, 0xCAFE_0000, 0x0000_BABE]);
        out.clear();
        assert!(dec32.decode_leaf_rotated_32(1, 0, &[32, 0, 0], 32, &zero, &mut out));
        assert_eq!(out, [0xDEAD_BEEF, 0, 0]);
        assert_eq!((dec32.pos, dec32.num_used_bits), (1, 0));

        let mut tmp = 0u32;
        assert!(dec32.decode_least_significant_bits32(16, &mut tmp));
        assert_eq!(tmp, 0xCAFE);
        out.clear();
        assert!(dec32.decode_leaf_rotated_32(1, 1, &[0, 32, 0], 32, &zero, &mut out));
        assert_eq!(out, [0, 0, 0]);
        assert_eq!((dec32.pos, dec32.num_used_bits), (2, 16));
        let mut tail = 0u32;
        assert!(dec32.decode_least_significant_bits32(16, &mut tail));
        assert_eq!(tail, 0xBABE);
        assert_eq!((dec32.pos, dec32.num_used_bits), (3, 0));
    }

    #[test]
    fn decode_leaf_rotated_64_handles_boundaries_and_truncation() {
        let mut dec = DirectBitDecoder::new();
        let mut out = Vec::new();
        let zero6 = [0u32; 6];
        let zero3 = [0u32; 3];

        // Validation guards.
        assert!(!dec.decode_leaf_rotated_64(1, 0, &[16, 16, 0], 32, &zero3, &mut out));
        assert!(!dec.decode_leaf_rotated_64(1, 0, &[32, 32, 1], 65, &zero3, &mut out));
        assert!(!dec.decode_leaf_rotated_64(1, 3, &[16, 16, 16], 48, &zero3, &mut out));
        assert!(!dec.decode_leaf_rotated_64(1, 0, &[33, 1, 0], 34, &zero3, &mut out));

        // Two-word exact boundary (total_bits = 64, used = 0, base ORing, rotated start_axis).
        dec.bits.extend_from_slice(&[0x1234_5678, 0x9ABC_DEF0]);
        assert!(dec.decode_leaf_rotated_64(
            1,
            1,
            &[32, 8, 24],
            64,
            &[0x8000_0000, 0x100, 0],
            &mut out
        ));
        assert_eq!(out, [0x8000_0000 | 0x9ABC_DEF0, 0x100 | 0x12, 0x34_5678]);
        assert_eq!((dec.pos, dec.num_used_bits), (2, 0));

        // Truncated second point preserves cursor after first point.
        let mut dec_trunc = DirectBitDecoder::new();
        dec_trunc
            .bits
            .extend_from_slice(&[0xAAAA_BBBB, 0xCCCC_0000]);
        out.clear();
        assert!(!dec_trunc.decode_leaf_rotated_64(2, 0, &[8, 8, 8, 8, 8, 8], 48, &zero6, &mut out));
        assert_eq!(out, [0xAA, 0xAA, 0xBB, 0xBB, 0xCC, 0xCC]);
        assert_eq!((dec_trunc.pos, dec_trunc.num_used_bits), (1, 16));

        // Three-word span (used = 16, total_bits = 52 -> used + total_bits = 68 > 64).
        let mut dec3 = DirectBitDecoder::new();
        dec3.bits
            .extend_from_slice(&[0xF00D_1234, 0x5678_9ABC, 0xDEF1_2345]);
        let mut prefix = 0u32;
        assert!(dec3.decode_least_significant_bits32(16, &mut prefix));
        assert_eq!(prefix, 0xF00D);
        out.clear();
        assert!(dec3.decode_leaf_rotated_64(1, 0, &[12, 20, 20], 52, &zero3, &mut out));
        assert_eq!(out, [0x123, 0x45678, 0x9ABCD]);
        assert_eq!((dec3.pos, dec3.num_used_bits), (2, 4));
        let mut tail = 0u32;
        assert!(dec3.decode_least_significant_bits32(28, &mut tail));
        assert_eq!(tail, 0xEF1_2345);
        assert_eq!((dec3.pos, dec3.num_used_bits), (3, 0));
    }
}
