//! Uncompressed (direct) bit encoder.
//!
//! [`DirectBitEncoder`] writes raw, non-entropy-coded bits packed into 32-bit
//! words. Encode-side counterpart of `DirectBitDecoder`. Port of Draco's
//! `direct_bit_encoder.h`.

use crate::encoder_buffer::EncoderBuffer;

#[derive(Default)]
pub struct DirectBitEncoder {
    bits: Vec<u32>,
    local_bits: u64,
    num_local_bits: u32,
}

impl DirectBitEncoder {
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
        self.local_bits |= u64::from(bit) << (63 - self.num_local_bits);
        self.num_local_bits += 1;
        if self.num_local_bits == 32 {
            self.bits.push((self.local_bits >> 32) as u32);
            self.local_bits = 0;
            self.num_local_bits = 0;
        }
    }

    #[inline]
    pub fn encode_least_significant_bits32(&mut self, nbits: u32, value: u32) {
        assert!(nbits > 0 && nbits <= 32);
        self.encode_bits_valid_width(nbits, value);
    }

    /// Same as [`Self::encode_least_significant_bits32`] for crate-internal
    /// callers (`DynamicIntegerPointsKdTreeEncoder::encode_leaf_fixed`) that
    /// have already validated `1 <= nbits <= bit_length <= 32`.
    #[inline]
    pub(crate) fn encode_bits_valid_width(&mut self, nbits: u32, value: u32) {
        debug_assert!(nbits > 0 && nbits <= 32);

        // Shifting left by `64 - nbits` discards bits above `nbits` past bit 63,
        // and shifting right by `num_local_bits` places the payload immediately
        // below the `num_local_bits` buffered in the top bits of `local_bits`.
        self.local_bits |= ((value as u64) << (64 - nbits)) >> self.num_local_bits;
        self.num_local_bits += nbits;
        if self.num_local_bits >= 32 {
            self.bits.push((self.local_bits >> 32) as u32);
            self.local_bits <<= 32;
            self.num_local_bits -= 32;
        }
    }

    #[inline(always)]
    pub(crate) fn batch(&mut self, f: impl FnOnce(&mut DirectBitBatch<'_>)) {
        let mut b = DirectBitBatch {
            bits: &mut self.bits,
            local_bits: self.local_bits,
            num_local_bits: self.num_local_bits,
        };
        f(&mut b);
        self.local_bits = b.local_bits;
        self.num_local_bits = b.num_local_bits;
    }

    pub fn end_encoding(&mut self, target_buffer: &mut EncoderBuffer) {
        self.bits.push((self.local_bits >> 32) as u32);
        let size_in_bytes = (self.bits.len() as u32) * 4;
        target_buffer.encode_u32(size_in_bytes);
        target_buffer.encode_u32_slice(&self.bits);
        self.clear();
    }
}

pub(crate) struct DirectBitBatch<'a> {
    bits: &'a mut Vec<u32>,
    local_bits: u64,
    num_local_bits: u32,
}

impl DirectBitBatch<'_> {
    #[inline(always)]
    pub(crate) fn encode_bits(&mut self, nbits: u32, value: u32) {
        debug_assert!(nbits > 0 && nbits <= 32);
        self.local_bits |= ((value as u64) << (64 - nbits)) >> self.num_local_bits;
        self.num_local_bits += nbits;
        if self.num_local_bits >= 32 {
            self.bits.push((self.local_bits >> 32) as u32);
            self.local_bits <<= 32;
            self.num_local_bits -= 32;
        }
    }
}
