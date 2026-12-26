//! Multi-symbol rANS encoder.
//!
//! [`RAnsSymbolEncoder`] builds a probability table from symbol frequencies and
//! rANS-encodes symbols at a compile-time precision (`RANS_PRECISION_BITS`).
//! Encode-side counterpart of `RAnsSymbolDecoder`. Port of Draco's
//! `rans_symbol_encoder.h`.

use crate::ans::{AnsCoder, ReciprocalStep};
use crate::encoder_buffer::EncoderBuffer;
use crate::rans_symbol_coding::RAnsSymbol;

pub struct RAnsSymbolEncoder<const RANS_PRECISION_BITS: u32> {
    pub ans: AnsCoder,
    /// What writing each symbol does to the state, with the division by its
    /// probability turned into a multiplication. Built by `create`: one entry
    /// per symbol of the alphabet, or one per entry of `step_ids`.
    steps: Vec<EncodeStep>,
    /// The symbols `steps` covers, ascending, when the alphabet is
    /// [sparse](is_sparse). Empty when `steps` is indexed by symbol.
    step_ids: Vec<u32>,
}

/// Whether an alphabet of `alphabet` symbols is so much wider than the
/// `num_values` values coded in it that a table over the whole of it costs
/// more than searching the symbols that occur. A small mesh at a fine
/// quantization is such a case: a few hundred values, 2^16 possible symbols.
pub(crate) fn is_sparse(num_values: usize, alphabet: usize) -> bool {
    alphabet / 16 > num_values
}

/// Symbol `id`, which occurs in the input, and its share of the precision.
#[derive(Clone, Copy)]
struct UsedSymbol {
    id: u32,
    prob: u32,
}

/// One symbol's write, `state -> (state / prob) * precision + state % prob +
/// cum_prob`, as `state + bias + q * complement` with `q = state / prob` taken
/// by a multiply and a shift.
///
/// The quotient is exact for every state below 2^31 (Alverson, as `ryg_rans`
/// uses it): `reciprocal` is `ceil(2^(31 + s) / prob)` for `s = ceil(log2
/// prob)`, and the product's high word shifted by `s - 1` is the floor. The
/// state a symbol is written from is below `renorm_bound`, at most 2^30. A
/// probability of one has no such reciprocal and takes `2^32 - 1` with no shift,
/// which gives `state - 1` for the quotient, and the bias carries the missing
/// `precision - 1`: `state + cum + precision - 1 + (state - 1)(precision - 1)`
/// is `state * precision + cum`.
#[derive(Clone, Copy, Default)]
struct EncodeStep(ReciprocalStep);

impl EncodeStep {
    fn new(sym: RAnsSymbol, precision: u32, renorm_bound: u32) -> Self {
        Self(ReciprocalStep::new(
            sym.prob,
            precision,
            renorm_bound,
            sym.cum_prob,
        ))
    }

    #[inline(always)]
    fn renorm_bound(self) -> u32 {
        self.0.renorm_bound
    }

    #[inline(always)]
    fn write(self, state: u32) -> u32 {
        self.0.advance_state(state)
    }
}

impl<const RANS_PRECISION_BITS: u32> Default for RAnsSymbolEncoder<RANS_PRECISION_BITS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const RANS_PRECISION_BITS: u32> RAnsSymbolEncoder<RANS_PRECISION_BITS> {
    const RANS_PRECISION: u32 = 1 << RANS_PRECISION_BITS;
    const L_RANS_BASE: u32 = Self::RANS_PRECISION * 4;

    pub fn new() -> Self {
        Self {
            ans: AnsCoder::new(),
            steps: Vec::new(),
            step_ids: Vec::new(),
        }
    }

    pub fn create(
        &mut self,
        frequencies: &[u64],
        num_symbols: usize,
        buffer: &mut EncoderBuffer,
    ) -> bool {
        let counts: Vec<(u32, u64)> = (0u32..)
            .zip(&frequencies[..num_symbols.min(frequencies.len())])
            .filter(|&(_, &count)| count > 0)
            .map(|(id, &count)| (id, count))
            .collect();
        self.create_from_counts(&counts, buffer)
    }

    /// [`Self::create`] from the symbols that occur, ascending, each with how
    /// often it does. The cost follows their number, not the alphabet's size.
    pub(crate) fn create_from_counts(
        &mut self,
        counts: &[(u32, u64)],
        buffer: &mut EncoderBuffer,
    ) -> bool {
        let Some(&(last_id, _)) = counts.last() else {
            return false;
        };
        let total_freq: u64 = counts.iter().map(|&(_, count)| count).sum();
        let num_symbols = last_id as usize + 1;

        let total_freq_d = total_freq as f64;
        let rans_precision_d = Self::RANS_PRECISION as f64;

        let mut total_rans_prob: u32 = 0;
        let mut table: Vec<UsedSymbol> = counts
            .iter()
            .map(|&(id, count)| {
                let share = count as f64 / total_freq_d;
                let prob = ((share * rans_precision_d + 0.5) as u32).max(1);
                total_rans_prob += prob;
                UsedSymbol { id, prob }
            })
            .collect();

        #[cfg(feature = "debug_logs")]
        if crate::debug_env_enabled("DRACO_DEBUG_CMP") {
            debug_log!(
                "RUST RANS create: num_symbols={} total_freq={} precision={}",
                num_symbols,
                total_freq,
                Self::RANS_PRECISION
            );
            debug_log!("RUST RANS counts: {:?}", counts);
            debug_log!(
                "RUST RANS initial probs (before norm): {:?}",
                table.iter().map(|s| (s.id, s.prob)).collect::<Vec<_>>()
            );
        }

        if total_rans_prob < Self::RANS_PRECISION {
            // The last of the most probable, as upstream's stable sort leaves it.
            if let Some(largest) = table.iter_mut().max_by_key(|sym| sym.prob) {
                largest.prob += Self::RANS_PRECISION - total_rans_prob;
            }
        } else if total_rans_prob > Self::RANS_PRECISION {
            let mut sorted: Vec<usize> = (0..table.len()).collect();
            // Stable, to match C++ std::stable_sort.
            sorted.sort_by_key(|&index| table[index].prob);
            // Upstream sorts the whole alphabet and never adjusts the first
            // entry: a symbol that does not occur, if there is one.
            let first = usize::from(table.len() == num_symbols);

            let mut error = total_rans_prob as i32 - Self::RANS_PRECISION as i32;
            while error > 0 {
                let act_total_prob_d = total_rans_prob as f64;
                let act_rel_error_d = rans_precision_d / act_total_prob_d;

                for j in (first..table.len()).rev() {
                    let prob = &mut table[sorted[j]].prob;
                    if *prob <= 1 {
                        if j == table.len() - 1 {
                            return false;
                        }
                        break;
                    }

                    let new_prob = (act_rel_error_d * f64::from(*prob)).floor() as i32;
                    let mut fix = *prob as i32 - new_prob;
                    if fix == 0 {
                        fix = 1;
                    }
                    if fix >= *prob as i32 {
                        fix = *prob as i32 - 1;
                    }
                    if fix > error {
                        fix = error;
                    }

                    *prob -= fix as u32;
                    total_rans_prob -= fix as u32;
                    error -= fix;
                    if total_rans_prob == Self::RANS_PRECISION {
                        break;
                    }
                }
            }
        }

        if table.iter().map(|sym| sym.prob).sum::<u32>() != Self::RANS_PRECISION {
            return false;
        }

        let bound_per_prob = (Self::L_RANS_BASE / Self::RANS_PRECISION) * crate::ans::ANS_IO_BASE;
        let mut cum_prob = 0;
        let steps = table.iter().map(|&UsedSymbol { id, prob }| {
            let sym = RAnsSymbol { prob, cum_prob };
            cum_prob += prob;
            let step = EncodeStep::new(sym, Self::RANS_PRECISION, bound_per_prob * prob);
            (id, step)
        });
        self.steps.clear();
        self.step_ids.clear();
        if is_sparse(total_freq as usize, num_symbols) {
            (self.step_ids, self.steps) = steps.unzip();
        } else {
            self.steps.resize(num_symbols, EncodeStep::default());
            for (id, step) in steps {
                self.steps[id as usize] = step;
            }
        }

        Self::encode_table(&table, num_symbols, buffer)
    }

    fn encode_table(table: &[UsedSymbol], num_symbols: usize, buffer: &mut EncoderBuffer) -> bool {
        // C++ v1.x writes num_symbols as u32; v2.0+ uses varint.
        let bitstream_version = buffer.bitstream_version();
        if bitstream_version < 0x0200 {
            buffer.encode_u32(num_symbols as u32);
        } else {
            buffer.encode_varint(num_symbols as u64);
        }

        // A run of zero-probability symbols is written as one byte carrying the
        // run length, tagged with token 3. That token used to mean "three extra
        // probability bytes" -- a width no probability reaches, which is why it
        // could be repurposed -- and the repurposing landed in Draco 0.10.0,
        // whose bitstream is 1.2. So a 1.2 stream may carry the run, and a 1.1
        // stream may not: 0.9.1 reads token 3 as a byte count and desynchronises
        // on the whole table.
        //
        // The asymmetry is why nothing noticed. An old stream never contains
        // token 3, so every later decoder reads one; only the reverse direction
        // breaks, and the reverse direction is exactly what writing 1.1 is.
        let pre_zero_run_table = bitstream_version != 0 && bitstream_version < 0x0102;

        // A run byte is token 3 in the low two bits and, above them, one less
        // than the length of the run.
        const LONGEST_RUN: u32 = 1 << 6;
        let mut next_id = 0;
        for &UsedSymbol { id, prob } in table {
            let mut gap = id - next_id;
            next_id = id + 1;
            while gap > 0 {
                let run = if pre_zero_run_table {
                    buffer.encode_u8(0);
                    1
                } else {
                    let run = gap.min(LONGEST_RUN);
                    buffer.encode_u8(((run - 1) as u8) << 2 | 3);
                    run
                };
                gap -= run;
            }

            let num_extra_bytes = match prob {
                0..=0x3F => 0,
                0x40..=0x3FFF => 1,
                0x4000..=0x3F_FFFF => 2,
                _ => return false,
            };
            buffer.encode_u8(((prob as u8) << 2) | num_extra_bytes);
            for b in 0..num_extra_bytes {
                buffer.encode_u8((prob >> (8 * (b + 1) - 2)) as u8);
            }
        }
        true
    }

    pub fn start_encoding(&mut self, _buffer: &mut EncoderBuffer) {
        self.ans.write_init(Self::L_RANS_BASE);
    }

    /// Starts rANS encoding and reserves space for the expected output bytes.
    pub(crate) fn start_encoding_with_capacity(
        &mut self,
        _buffer: &mut EncoderBuffer,
        byte_capacity: usize,
    ) {
        self.ans
            .write_init_with_capacity(Self::L_RANS_BASE, byte_capacity);
    }

    pub fn encode_symbol(&mut self, symbol: u32) {
        let index = if self.step_ids.is_empty() {
            symbol as usize
        } else {
            self.step_ids
                .binary_search(&symbol)
                .expect("a symbol the table was built from")
        };
        self.rans_write(self.steps[index]);
    }

    pub fn end_encoding(&mut self, buffer: &mut EncoderBuffer) {
        let _len = self
            .ans
            .write_end(true)
            .expect("ANS state should always be valid for symbol encoding");
        let data = self.ans.data();
        let bytes_written = data.len() as u64;

        // C++ v1.x writes the byte count as a fixed u64; v2.0+ uses varint.
        let bitstream_version = buffer.bitstream_version();
        if bitstream_version < 0x0200 {
            buffer.encode_u64(bytes_written);
        } else {
            buffer.encode_varint(bytes_written);
        }
        buffer.encode_data(data);
    }

    fn rans_write(&mut self, step: EncodeStep) {
        // Hot path: the renormalization loop's divide and modulo are by
        // ANS_IO_BASE (256), a constant, so they are a shift and a mask.
        let mut state = self.ans.state;
        while state >= step.renorm_bound() {
            // ANS_IO_BASE is 256.
            self.ans.buf.push((state & 0xFF) as u8);
            state >>= 8;
        }
        // The division by the symbol's probability, which upstream spells as
        // `/` and `%`, is the reciprocal multiply `EncodeStep` holds: the
        // hardware `div` sat on the state's dependency chain, and every symbol
        // waits on that chain.
        self.ans.state = step.write(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of zero-probability symbols is written one byte each below 1.2.
    ///
    /// Token 3 in the low two bits means "this byte carries a run length of
    /// zero-probability symbols", and it means that only from Draco 0.10.0,
    /// whose bitstream is 1.2. Before that it meant "three extra probability
    /// bytes" -- a width no probability reaches, which is why it could be taken
    /// over. So 0.9.1 reads a run byte as a length prefix and desynchronises on
    /// the rest of the table, and a 1.1 stream must not contain one.
    ///
    /// The asymmetry hid this: an old stream never contains token 3, so every
    /// later decoder reads one. Only writing the old version breaks, and that
    /// direction had no reader in the test suite until draco_decoder 0.9.1 was
    /// pointed at it.
    fn table_bytes(major: u8, minor: u8) -> Vec<u8> {
        // Gaps between the used symbols are what produce zero-probability runs.
        let mut frequencies = vec![0u64; 64];
        for symbol in [0usize, 17, 40, 63] {
            frequencies[symbol] = 64;
        }
        let mut buffer = EncoderBuffer::new();
        buffer.set_version(major, minor);
        let mut encoder = RAnsSymbolEncoder::<12>::new();
        assert!(
            encoder.create(&frequencies, frequencies.len(), &mut buffer),
            "v{major}.{minor}: create"
        );
        buffer.data().to_vec()
    }

    fn carries_zero_run_token(bytes: &[u8]) -> bool {
        // Past the u32 symbol count that pre-2.0 writes.
        bytes[4..].iter().any(|byte| byte & 3 == 3)
    }

    /// The reciprocal write is the division it replaces, for every precision
    /// the coder uses. A floor that is off by one shows first where the state
    /// crosses a multiple of the probability and at the top of the state's
    /// range, so those are checked for every probability in the small range and
    /// a stride through the rest, beside a scatter of states in between.
    #[test]
    fn a_reciprocal_write_is_the_division_it_replaces() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for bits in 12..=20u32 {
            let precision = 1u32 << bits;
            let probs = (1..=4096u32.min(precision))
                .chain((4096..precision).step_by(37))
                .chain([precision - 1, precision]);
            for prob in probs {
                let cum_prob = (precision - prob) / 2;
                let sym = RAnsSymbol { prob, cum_prob };
                let bound = 4 * 256 * prob;
                let step = EncodeStep::new(sym, precision, bound);
                let top = bound - 1;
                let mut states = vec![bound / 256, top, top / prob * prob, top / prob * prob - 1];
                for _ in 0..8 {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    states.push(bound / 256 + (seed % u64::from(bound - bound / 256)) as u32);
                }
                for state in states {
                    let expected = (state / prob) * precision + state % prob + cum_prob;
                    assert_eq!(
                        step.write(state),
                        expected,
                        "precision 2^{bits}, probability {prob}, state {state}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_zero_run_token_is_written_only_from_1_2() {
        assert!(
            !carries_zero_run_token(&table_bytes(1, 1)),
            "1.1 must not carry the run token"
        );
        assert!(
            carries_zero_run_token(&table_bytes(1, 2)),
            "1.2 is expected to use the run token, or this test proves nothing"
        );
    }

    /// The sparse form of the steps is a different way to look a symbol up, not
    /// a different coder. Counts scaled by a constant give the same
    /// probabilities, and enough values to take the dense form.
    #[test]
    fn a_sparse_alphabet_codes_as_a_dense_one() {
        let counts = [(3u32, 5u64), (4, 1), (900, 7), (40_000, 2), (65_535, 1)];
        let encode = |scale: u64| {
            let scaled = counts.map(|(id, count)| (id, count * scale));
            let mut buffer = EncoderBuffer::new();
            buffer.set_version(2, 2);
            let mut encoder = RAnsSymbolEncoder::<12>::new();
            assert!(encoder.create_from_counts(&scaled, &mut buffer));
            encoder.start_encoding(&mut buffer);
            for (id, count) in counts {
                for _ in 0..count {
                    encoder.encode_symbol(id);
                }
            }
            encoder.end_encoding(&mut buffer);
            (encoder.step_ids.is_empty(), buffer.data().to_vec())
        };
        let (dense, sparse_bytes) = encode(1);
        assert!(!dense, "16 values over 2^16 symbols are sparse");
        let (dense, dense_bytes) = encode(1000);
        assert!(dense, "16000 values over 2^16 symbols are not");
        assert_eq!(sparse_bytes, dense_bytes);
    }
}
