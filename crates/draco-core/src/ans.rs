//! Asymmetric Numeral System (rANS) entropy coder primitives.
//!
//! [`AnsCoder`] and `AnsDecoder` implement the low-level rANS state machine
//! that backs Draco's symbol and bit coders. This is the Rust port of Draco's
//! `ans.h`; the higher-level entropy coders live in the `rans_*` modules and
//! drive these primitives.

pub const ANS_P8_PRECISION: u32 = 256;
pub const ANS_L_BASE: u32 = 4096;
pub const ANS_IO_BASE: u32 = 256;

/// Precomputed Alverson reciprocal step for division-free rANS/rABS encoding.
///
/// Replaces `state / prob` with `((state * reciprocal) >> 32) >> shift`, where
/// `reciprocal = ceil(2^(31 + l) / prob)` and `l = bitlen(prob - 1)`. The
/// error of the rounded-up reciprocal is below `prob <= 2^l`, which keeps the
/// quotient exact for every `state < 2^31`. `prob == 1` has no such
/// reciprocal and folds the division into `bias` instead (`quot = state - 1`).
#[cfg(feature = "encoder")]
#[derive(Clone, Copy, Default)]
pub(crate) struct ReciprocalStep {
    pub(crate) renorm_bound: u32,
    pub(crate) reciprocal: u32,
    pub(crate) shift: u32,
    pub(crate) bias: u32,
    pub(crate) complement: u32,
}

#[cfg(feature = "encoder")]
impl ReciprocalStep {
    #[inline]
    pub(crate) fn new(prob: u32, precision: u32, renorm_bound: u32, bias: u32) -> Self {
        let complement = precision - prob;
        if prob < 2 {
            return Self {
                renorm_bound,
                reciprocal: u32::MAX,
                shift: 0,
                bias: bias + precision - 1,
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
    pub(crate) fn advance_state(self, state: u32) -> u32 {
        let quotient = ((u64::from(state) * u64::from(self.reciprocal)) >> 32) as u32 >> self.shift;
        state
            .wrapping_add(self.bias)
            .wrapping_add(quotient.wrapping_mul(self.complement))
    }
}

pub struct AnsCoder {
    pub buf: Vec<u8>,
    pub state: u32,
    pub l_base: u32,
}

impl Default for AnsCoder {
    fn default() -> Self {
        Self {
            buf: Vec::new(),
            state: ANS_L_BASE,
            l_base: ANS_L_BASE,
        }
    }
}

impl AnsCoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write_init(&mut self, l_base: u32) {
        self.buf.clear();
        self.l_base = l_base;
        self.state = l_base;
    }

    /// Initializes the encoder state and reserves space for the emitted byte stream.
    #[cfg(feature = "encoder")]
    pub(crate) fn write_init_with_capacity(&mut self, l_base: u32, byte_capacity: usize) {
        self.write_init(l_base);
        self.buf.reserve(byte_capacity);
    }

    /// Serialize the final coder state to the buffer tail.
    ///
    /// `allow_four_byte_state` mirrors [`AnsDecoder::read_init`]: the multi-symbol
    /// rANS coder uses the 4-byte (0xC0) encoding for states up to `1 << 30`,
    /// while the binary rABS coder never exceeds a 3-byte state and treats the
    /// 0xC0 tag as out of range.
    pub fn write_end(
        &mut self,
        allow_four_byte_state: bool,
    ) -> Result<usize, crate::status::DracoError> {
        let state = self.state - self.l_base;
        if state < (1 << 6) {
            self.buf.push(state as u8);
        } else if state < (1 << 14) {
            self.buf.push((state & 0xFF) as u8);
            self.buf.push(((0x01 << 6) + ((state >> 8) & 0x3F)) as u8);
        } else if state < (1 << 22) {
            self.buf.push((state & 0xFF) as u8);
            self.buf.push(((state >> 8) & 0xFF) as u8);
            self.buf.push(((0x02 << 6) + ((state >> 16) & 0x3F)) as u8);
        } else if allow_four_byte_state && state < (1 << 30) {
            self.buf.push((state & 0xFF) as u8);
            self.buf.push(((state >> 8) & 0xFF) as u8);
            self.buf.push(((state >> 16) & 0xFF) as u8);
            self.buf.push(((0x03 << 6) + ((state >> 24) & 0x3F)) as u8);
        } else {
            return Err(crate::status::DracoError::general(format!(
                "State is too large to be serialized: {state}"
            )));
        }
        Ok(self.buf.len())
    }

    #[inline]
    /// Reference C++-parity binary rABS write (division-based). Kept as a
    /// reference oracle for unit tests; production encoding goes through
    /// `RAnsBitEncoder`, which divides through `ReciprocalStep` instead.
    pub fn rabs_desc_write(&mut self, val: bool, p0: u8) {
        let p = ANS_P8_PRECISION - p0 as u32;
        let l_s = if val { p } else { p0 as u32 };

        if self.state >= ANS_L_BASE / ANS_P8_PRECISION * ANS_IO_BASE * l_s {
            // ANS_IO_BASE is 256.
            self.buf.push((self.state & 0xFF) as u8);
            self.state >>= 8;
        }

        let quot = self.state / l_s;
        let rem = self.state - quot * l_s;
        self.state = quot * ANS_P8_PRECISION + rem + if val { 0 } else { p };
    }

    #[inline]
    pub fn rabs_desc_write_bits(&mut self, val: u32, bit_length: u32) {
        let limit = (self.l_base >> bit_length) * ANS_IO_BASE;
        if self.state >= limit {
            // ANS_IO_BASE is 256.
            self.buf.push((self.state & 0xFF) as u8);
            self.state >>= 8;
        }

        let mask = (1 << bit_length) - 1;
        let quot = self.state >> bit_length;
        let rem = self.state & mask;

        self.state = (quot << (bit_length + 8)) + rem + val;
    }

    pub fn data(&self) -> &[u8] {
        &self.buf
    }
}

pub struct AnsDecoder<'a> {
    pub buf: &'a [u8],
    pub buf_offset: usize,
    pub state: u32,
    pub l_base: u32,
}

impl<'a> AnsDecoder<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            buf_offset: 0,
            state: 0,
            l_base: ANS_L_BASE,
        }
    }

    /// A decoder over no data whose reads with `p1 == 0` in
    /// [`AnsDecoder::rabs_desc_read_p1`] all return `false` without changing
    /// it: with `state == 0` and `l_base == 0` normalization reads nothing,
    /// and `0 < 0` decodes a zero that keeps the state at zero.
    #[cfg(feature = "decoder")]
    pub(crate) const fn inactive() -> AnsDecoder<'static> {
        AnsDecoder {
            buf: &[],
            buf_offset: 0,
            state: 0,
            l_base: 0,
        }
    }

    #[inline(always)]
    pub fn read_normalize(&mut self) {
        if self.state < self.l_base {
            // `read_init` establishes `buf_offset <= buf.len()` and this loop
            // only decrements it via `checked_sub(1)`. Clamping with `.min` is
            // a no-op under that invariant and lets LLVM prove `offset < buf.len()`
            // to elide the bounds check on `self.buf[offset]`.
            let mut offset = self.buf_offset.min(self.buf.len());
            while self.state < self.l_base {
                let Some(next) = offset.checked_sub(1) else {
                    break;
                };
                offset = next;
                self.state = (self.state << 8) | self.buf[offset] as u32;
            }
            self.buf_offset = offset;
        }
    }

    /// [`Self::read_normalize`] for binary rABS, taking its one byte without a
    /// branch on whether it is needed.
    ///
    /// Whether a bit read needs a byte depends on the bits themselves, so a
    /// branch on it mispredicts about as often as it is taken; the byte is
    /// loaded either way and kept by a select. Whether a byte is left at all
    /// changes once per stream, so that branch is predicted.
    ///
    /// While bytes remain, one is always enough: a read starts from a state of
    /// at least `l_base = 16 * ANS_P8_PRECISION` and leaves at least `16` of
    /// it (with `quot >= 16`, both arms keep `quot * min(p, 256 - p) >= 16`),
    /// and `16 << 8 == l_base`. A state still below `l_base` after the select
    /// is one whose bytes have run out, or one built outside that window; the
    /// loop takes it from there, so the result is the loop's for any state.
    #[cold]
    #[inline(never)]
    pub(crate) fn read_normalize_cold(&mut self) {
        self.read_normalize();
    }

    #[inline(always)]
    fn rabs_desc_read_with_lbase(&mut self, p: u32, l_base: u32) -> bool {
        let mut x = self.state;
        if let Some(&byte) = self.buf.get(self.buf_offset.wrapping_sub(1)) {
            let need = x < l_base;
            let refilled = (x << 8) | u32::from(byte);
            x = if need { refilled } else { x };
            self.buf_offset -= usize::from(need);
            if x < l_base {
                self.state = x;
                self.read_normalize_cold();
                x = self.state;
            }
        } else if x < l_base && self.buf_offset > 0 {
            self.read_normalize_cold();
            x = self.state;
        }

        let quot = x / ANS_P8_PRECISION;
        let rem = x % ANS_P8_PRECISION;
        let xn = quot * p;
        let val = rem < p;

        self.state = if val { xn + rem } else { x - xn - p };
        val
    }

    /// Initialize the decoder state from the tail of the buffer.
    ///
    /// `allow_four_byte_state` selects between the two C++ variants: the
    /// multi-symbol rANS decoder (`RAnsDecoder::read_init`) accepts the `0xC0`
    /// tag as a 4-byte (30-bit) final-state encoding, while the binary rABS
    /// decoder (`ans_read_init`) treats that tag as malformed. Both then reject
    /// any state that lands outside the `[l_base, l_base * ANS_IO_BASE)` window.
    pub fn read_init(&mut self, l_base: u32, allow_four_byte_state: bool) -> bool {
        self.l_base = l_base;
        self.buf_offset = self.buf.len();
        if self.buf_offset == 0 {
            return false;
        }

        let val = self.buf[self.buf_offset - 1];
        self.buf_offset -= 1;

        if (val & 0xC0) == 0x00 {
            self.state = (val & 0x3F) as u32 + self.l_base;
        } else if (val & 0xC0) == 0x40 {
            if self.buf_offset == 0 {
                return false;
            }
            let val0 = self.buf[self.buf_offset - 1];
            self.buf_offset -= 1;
            let state = ((val as u32 & 0x3F) << 8) | val0 as u32;
            self.state = state + self.l_base;
        } else if (val & 0xC0) == 0x80 {
            if self.buf_offset < 2 {
                return false;
            }
            let val0 = self.buf[self.buf_offset - 1];
            let val1 = self.buf[self.buf_offset - 2];
            self.buf_offset -= 2;
            let state = ((val as u32 & 0x3F) << 16) | ((val0 as u32) << 8) | val1 as u32;
            self.state = state + self.l_base;
        } else if allow_four_byte_state {
            // 0xC0 tag: 4-byte (30-bit) final state, only emitted by the
            // multi-symbol rANS encoder.
            if self.buf_offset < 3 {
                return false;
            }
            let val0 = self.buf[self.buf_offset - 1];
            let val1 = self.buf[self.buf_offset - 2];
            let val2 = self.buf[self.buf_offset - 3];
            self.buf_offset -= 3;
            let state = ((val as u32 & 0x3F) << 24)
                | ((val0 as u32) << 16)
                | ((val1 as u32) << 8)
                | val2 as u32;
            self.state = state + self.l_base;
        } else {
            return false;
        }

        self.state < self.l_base * ANS_IO_BASE
    }

    #[inline]
    /// Reference C++-parity binary rABS read taking `p0`. Kept as a reference
    /// oracle for unit tests; production decoding uses
    /// [`Self::rabs_desc_read_p1`].
    pub fn rabs_desc_read(&mut self, p0: u8) -> bool {
        self.rabs_desc_read_p1(ANS_P8_PRECISION - u32::from(p0))
    }

    /// Reads one binary rABS symbol using precomputed `p1 = ANS_P8_PRECISION - p0`.
    ///
    /// With an inactive decoder and `p1 == 0` this reads nothing, leaves
    /// the decoder as it was and returns `false`.
    #[inline]
    pub(crate) fn rabs_desc_read_p1(&mut self, p: u32) -> bool {
        self.rabs_desc_read_with_lbase(p, self.l_base)
    }

    /// Specialized [`Self::rabs_desc_read_p1`] for `RAnsBitDecoder`, whose
    /// `l_base` is always `ANS_L_BASE` when active (and `buf` is empty when
    /// inactive, so the refill branch is not taken).
    #[cfg(any(feature = "decoder", test))]
    #[inline(always)]
    pub(crate) fn rabs_desc_read_p1_default_lbase(&mut self, p: u32) -> bool {
        debug_assert!(self.buf.is_empty() || self.l_base == ANS_L_BASE);
        self.rabs_desc_read_with_lbase(p, ANS_L_BASE)
    }
}

#[cfg(test)]
mod tests {
    use super::{AnsDecoder, ANS_L_BASE, ANS_P8_PRECISION};

    /// The binary rABS read with the normalization loop, as upstream has it.
    fn rabs_read_with_loop(d: &mut AnsDecoder<'_>, p: u32) -> bool {
        d.read_normalize();
        let x = d.state;
        let (quot, rem) = (x / ANS_P8_PRECISION, x % ANS_P8_PRECISION);
        let val = rem < p;
        d.state = if val {
            quot * p + rem
        } else {
            x - quot * p - p
        };
        val
    }

    /// The one-byte refill reads what the loop reads, from any state: those
    /// inside the rABS window, where one byte is always enough, and those
    /// below it, which only a drained or hand-built decoder holds.
    #[test]
    fn rabs_read_matches_the_normalization_loop() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let bytes: Vec<u8> = (0..64).map(|_| next() as u8).collect();
        for case in 0..4000u32 {
            let len = (next() % 12) as usize;
            let buf = &bytes[..len];
            let state = match case % 5 {
                0 => ANS_L_BASE + (next() % u64::from(ANS_L_BASE * 255)) as u32,
                1 => (next() % 16) as u32,
                2 => (next() % u64::from(ANS_L_BASE)) as u32,
                3 => [15, 16, ANS_L_BASE - 1, ANS_L_BASE][(next() % 4) as usize],
                _ => next() as u32 >> (next() % 32),
            };
            let p = match case % 7 {
                0 => 1,
                1 => ANS_P8_PRECISION,
                _ => 1 + (next() % u64::from(ANS_P8_PRECISION)) as u32,
            };
            let offset = (next() % 14) as usize;
            let mut fast = AnsDecoder {
                buf,
                buf_offset: offset,
                state,
                l_base: ANS_L_BASE,
            };
            let mut fast_const = AnsDecoder { ..fast };
            let mut slow = AnsDecoder { ..fast };
            for _ in 0..24 {
                let expected = rabs_read_with_loop(&mut slow, p);
                assert_eq!(fast.rabs_desc_read_p1(p), expected, "case {case}");
                assert_eq!(
                    fast_const.rabs_desc_read_p1_default_lbase(p),
                    expected,
                    "case {case}"
                );
                assert_eq!(
                    (fast.state, fast.buf_offset),
                    (slow.state, slow.buf_offset),
                    "case {case}"
                );
                assert_eq!(
                    (fast_const.state, fast_const.buf_offset),
                    (slow.state, slow.buf_offset),
                    "case {case}"
                );
            }
        }
    }

    #[test]
    fn read_init_rejects_four_byte_final_state_tag_for_binary() {
        // The binary rABS path treats the 0xC0 tag as malformed.
        let mut decoder = AnsDecoder::new(&[0, 0, 0, 0xC0]);

        assert!(!decoder.read_init(ANS_L_BASE, false));
    }

    #[test]
    fn read_init_accepts_four_byte_final_state_tag_for_symbol() {
        // The multi-symbol rANS path reads the 0xC0 tag as a 4-byte final state.
        let mut decoder = AnsDecoder::new(&[0, 0, 0, 0xC0]);

        assert!(decoder.read_init(ANS_L_BASE, true));
        assert_eq!(decoder.state, ANS_L_BASE);
    }

    /// The tag in the last byte says how many bytes before it hold the rest of
    /// the state; a buffer holding fewer is refused, never read before its
    /// start. Upstream lacked the check for the four-byte tag, which read four
    /// bytes before a one-byte buffer.
    #[test]
    fn read_init_rejects_a_state_tag_the_buffer_is_too_short_for() {
        let short: [&[u8]; 6] = [
            &[0x40],
            &[0x80],
            &[0x00, 0x80],
            &[0xC0],
            &[0x00, 0xC0],
            &[0x00, 0x00, 0xC0],
        ];
        for buffer in short {
            let mut decoder = AnsDecoder::new(buffer);
            assert!(!decoder.read_init(ANS_L_BASE, true), "{buffer:02x?}");
        }
    }

    #[test]
    fn read_init_rejects_state_above_ans_window() {
        let mut decoder = AnsDecoder::new(&[0xff, 0xff, 0xbf]);

        assert!(!decoder.read_init(ANS_L_BASE, false));
    }
}
