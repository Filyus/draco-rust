//! Folded 32-bit integer coder.
//!
//! Encodes/decodes a 32-bit integer as a sequence of bits, each modeled by its
//! own binary rANS context ("folding"), so high-entropy and low-entropy bit
//! positions are coded separately. Used for KD-tree point-cloud attribute
//! values. Port of Draco's `folded_integer_coding`/`FoldedBit32` coders.

#[cfg(feature = "decoder")]
use crate::decoder_buffer::DecoderBuffer;
#[cfg(feature = "encoder")]
use crate::encoder_buffer::EncoderBuffer;
#[cfg(feature = "decoder")]
use crate::rans_bit_decoder::RAnsBitDecoder;
#[cfg(feature = "encoder")]
use crate::rans_bit_encoder::RAnsBitEncoder;

#[cfg(feature = "encoder")]
pub struct FoldedBit32Encoder {
    folded_number_encoders: Box<[RAnsBitEncoder; 32]>,
    bit_encoder: RAnsBitEncoder,
}

#[cfg(feature = "encoder")]
impl Default for FoldedBit32Encoder {
    fn default() -> Self {
        Self {
            folded_number_encoders: Box::new(std::array::from_fn(|_| RAnsBitEncoder::new())),
            bit_encoder: RAnsBitEncoder::new(),
        }
    }
}

#[cfg(feature = "encoder")]
impl FoldedBit32Encoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_encoding(&mut self) {
        for enc in self.folded_number_encoders.iter_mut() {
            enc.start_encoding();
        }
        self.bit_encoder.start_encoding();
    }

    #[inline]
    pub fn encode_bit(&mut self, bit: bool) {
        self.bit_encoder.encode_bit(bit);
    }

    #[inline]
    pub fn encode_least_significant_bits32(&mut self, nbits: u32, value: u32) {
        assert!(nbits > 0 && nbits <= 32);
        let mut shifted = value << (32 - nbits);
        for enc in &mut self.folded_number_encoders[..nbits as usize] {
            enc.encode_bit((shifted >> 31) != 0);
            shifted <<= 1;
        }
    }

    pub fn end_encoding(&mut self, target_buffer: &mut EncoderBuffer) {
        for enc in self.folded_number_encoders.iter_mut() {
            enc.end_encoding(target_buffer);
        }
        self.bit_encoder.end_encoding(target_buffer);
    }
}

#[cfg(feature = "decoder")]
pub struct FoldedBit32Decoder<'a> {
    folded_number_decoders: Vec<RAnsBitDecoder<'a>>,
    bit_decoder: RAnsBitDecoder<'a>,
}

#[cfg(feature = "decoder")]
impl<'a> Default for FoldedBit32Decoder<'a> {
    fn default() -> Self {
        Self {
            folded_number_decoders: (0..32).map(|_| RAnsBitDecoder::new()).collect(),
            bit_decoder: RAnsBitDecoder::new(),
        }
    }
}

#[cfg(feature = "decoder")]
impl<'a> FoldedBit32Decoder<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start_decoding(&mut self, source_buffer: &mut DecoderBuffer<'a>) -> bool {
        for dec in &mut self.folded_number_decoders {
            if !dec.start_decoding(source_buffer) {
                return false;
            }
        }
        self.bit_decoder.start_decoding(source_buffer)
    }

    /// Reads the next bit, answering `false` both for an encoded zero and for a
    /// spent stream.
    ///
    /// This is 32 rANS decoders plus one, so it inherits their limitation
    /// rather than [`DirectBitDecoder`]'s exact answer; see
    /// [`RAnsBitDecoder::decode_next_bit`].
    ///
    /// [`DirectBitDecoder`]: crate::direct_bit_decoder::DirectBitDecoder
    /// [`RAnsBitDecoder::decode_next_bit`]: crate::rans_bit_decoder::RAnsBitDecoder::decode_next_bit
    pub fn decode_next_bit(&mut self) -> bool {
        self.bit_decoder.decode_next_bit()
    }

    #[inline]
    pub fn decode_least_significant_bits32(&mut self, nbits: u32, value: &mut u32) -> bool {
        if nbits == 0 || nbits > 32 {
            return false;
        }
        let mut result = 0u32;
        for i in 0..nbits {
            let Some(decoder) = self.folded_number_decoders.get_mut(i as usize) else {
                return false;
            };
            let bit = decoder.decode_next_bit();
            result = (result << 1) + (bit as u32);
        }
        *value = result;
        true
    }

    pub fn end_decoding(&mut self) {
        self.bit_decoder.end_decoding();
        for dec in &mut self.folded_number_decoders {
            dec.end_decoding();
        }
    }
}

#[cfg(all(test, feature = "decoder"))]
mod tests {
    use super::*;

    #[test]
    fn decode_least_significant_bits32_rejects_invalid_bit_counts() {
        let mut decoder = FoldedBit32Decoder::new();
        let mut value = 123;

        assert!(!decoder.decode_least_significant_bits32(0, &mut value));
        assert!(!decoder.decode_least_significant_bits32(33, &mut value));
        assert_eq!(value, 123);
    }
}
