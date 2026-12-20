//! Dynamic integer-point KD-tree.
//!
//! The spatial-partitioning core behind KD-tree point-cloud coding: builds and
//! traverses a KD-tree over integer point coordinates ([`PointDVector`] backs
//! the point storage), emitting and consuming the per-node splits the attribute
//! coders entropy-code. Port of Draco's `dynamic_integer_points_kd_tree_*`.

#[cfg(feature = "decoder")]
use crate::decoder_buffer::DecoderBuffer;
#[cfg(feature = "decoder")]
use crate::direct_bit_decoder::DirectBitDecoder;
#[cfg(feature = "encoder")]
use crate::direct_bit_encoder::DirectBitEncoder;
#[cfg(feature = "encoder")]
use crate::encoder_buffer::EncoderBuffer;
#[cfg(feature = "decoder")]
use crate::folded_bit32_coder::FoldedBit32Decoder;
#[cfg(feature = "encoder")]
use crate::folded_bit32_coder::FoldedBit32Encoder;
#[cfg(feature = "decoder")]
use crate::rans_bit_decoder::RAnsBitDecoder;
#[cfg(feature = "encoder")]
use crate::rans_bit_encoder::RAnsBitEncoder;
#[cfg(feature = "decoder")]
use crate::status::DracoError;

fn most_significant_bit(value: u32) -> u32 {
    debug_assert!(value > 0);
    31 - value.leading_zeros()
}

/// What one split of a walk changed in its current row, kept so the walk can
/// put it back when it returns to a shallower node. The encoder and the
/// decoder walk the same tree in the same order and keep the same log.
#[cfg(any(feature = "encoder", feature = "decoder"))]
#[derive(Clone, Copy)]
struct SplitUndo {
    /// The depth of the node that split. Its row keeps the new level of
    /// `axis`. The row one deeper also has the split bit set in its base.
    depth: u32,
    axis: u32,
    old_level: u32,
    old_base: u32,
}

/// Makes room for a constant run: a node whose remaining bit length is zero,
/// emitted as `run_len` copies of one point without reading the stream.
///
/// Nothing in the stream backs such a run -- it is the alphabet-of-one case
/// `decode_budget` describes, bounded by the attribute admission the caller's
/// limits already made, and the declared count is all there is. Growing into
/// it value by value would double the buffer past the declared size and abort
/// on a refused allocation, so the first run that does not fit reserves the
/// rest of the declared output (`total_len` values) at once, exactly and
/// fallibly. Returns `false` when the allocator refuses.
#[cfg(feature = "decoder")]
fn reserve_constant_run(out: &mut Vec<u32>, total_len: usize, run_len: usize) -> bool {
    if out.capacity() - out.len() >= run_len {
        return true;
    }
    out.try_reserve_exact(total_len.saturating_sub(out.len()))
        .is_ok()
}

fn increment_mod(v: u32, m: u32) -> u32 {
    let next = v + 1;
    if next >= m {
        0
    } else {
        next
    }
}

/// The axis after `axis` in a scan that wraps from the last axis to the first.
#[inline(always)]
fn next_axis<const DIM: usize>(axis: usize) -> usize {
    if axis + 1 == DIM {
        0
    } else {
        axis + 1
    }
}

/// The per-axis bit widths a leaf still carries below `levels`, and their sum.
#[inline(always)]
fn leaf_widths<const DIM: usize>(bit_length: u32, levels: &[u32; DIM]) -> ([u32; DIM], u32) {
    let mut nbits = [0u32; DIM];
    let mut total_bits = 0u32;
    for j in 0..DIM {
        let nb = bit_length - levels[j];
        nbits[j] = nb;
        total_bits += nb;
    }
    (nbits, total_bits)
}

#[cfg(feature = "encoder")]
#[inline(always)]
fn bit_is_constant(all_fit: bool, axis_or: u32, axis_and: u32, bit: u32) -> bool {
    all_fit && ((axis_or & bit) == 0 || (axis_and & bit) != 0)
}

/// The axis a compression level 6 node of fewer than 64 points splits on:
/// the one split the fewest times, and the first of them on a tie. The stream
/// does not carry it, so the encoder and the decoder have to agree on it
/// bit for bit.
#[inline(always)]
fn shallowest_axis(levels: &[u32]) -> u32 {
    levels
        .iter()
        .enumerate()
        .min_by_key(|&(_, level)| *level)
        .map_or(0, |(axis, _)| axis as u32)
}

/// Evaluates `$body` with `$D` bound to the runtime dimension `$dim` as a
/// `const usize` when it is one of the specialized 3..=8, and `$fallback`
/// otherwise. Picking a const-generic instance takes a `match` on the runtime
/// value; this keeps the list of specialized dimensions in one place.
///
/// WebAssembly stops at 6: the instances for 7 and 8 weigh about 5 KB of
/// gzip in an encoder module, for dimensions a browser rarely sees.
macro_rules! with_fixed_dim {
    ($dim:expr, |$D:ident| $body:expr, _ => $fallback:expr $(,)?) => {
        match $dim {
            3 => {
                const $D: usize = 3;
                $body
            }
            4 => {
                const $D: usize = 4;
                $body
            }
            5 => {
                const $D: usize = 5;
                $body
            }
            6 => {
                const $D: usize = 6;
                $body
            }
            #[cfg(not(target_arch = "wasm32"))]
            7 => {
                const $D: usize = 7;
                $body
            }
            #[cfg(not(target_arch = "wasm32"))]
            8 => {
                const $D: usize = 8;
                $body
            }
            _ => $fallback,
        }
    };
}

/// [`PointDVector::partition`] for a dimension known at compile time.
///
/// Keeping `axis` as a runtime index rather than specializing `<DIM, AXIS>`
/// avoids generating up to 8 copies of the partition loop per dimension; on
/// 200k-point clouds that saves I-cache and makes encoding 3-6% faster while
/// shrinking the WebAssembly encoder module.
#[inline(always)]
fn partition_fixed<const DIM: usize>(pts: &mut [[u32; DIM]], axis: usize, value: u32) -> usize {
    const { assert!(DIM <= 8) };
    // Keep the tiny-node fast path free of block-buffer stack frames and
    // probe overhead by dispatching 12+ nodes out-of-line.
    if pts.len() >= LARGE_NODE {
        return partition_fixed_large::<DIM>(pts, axis, value);
    }
    if pts.len() >= MEDIUM_NODE {
        return partition_fixed_medium::<DIM>(pts, axis, value);
    }
    if pts.len() >= SMALL_NODE {
        return partition_fixed_small::<DIM>(pts, axis, value);
    }
    partition_fixed_scalar::<DIM>(pts, axis, value)
}

const SMALL_NODE: usize = 12;
const MEDIUM_NODE: usize = 32;
const LARGE_NODE: usize = 128;
const MIN_SMALL_TRANSITIONS: u32 = 2;
const MIN_MEDIUM_TRANSITIONS: u32 = 2;
const MIN_BLOCK_TRANSITIONS: u32 = 4;

#[inline(always)]
fn partition_fixed_scalar<const DIM: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
) -> usize {
    assert!(axis < DIM, "axis {axis} out of range for dimension {DIM}");
    let mut left = 0usize;
    let mut it = pts.iter_mut();
    while let Some(front_item) = it.next() {
        if front_item[axis] >= value {
            loop {
                let Some(back_item) = it.next_back() else {
                    return left;
                };
                if back_item[axis] < value {
                    std::mem::swap(front_item, back_item);
                    left += 1;
                    break;
                }
            }
        } else {
            left += 1;
        }
    }
    left
}

#[inline(always)]
fn partition_fixed_block<const DIM: usize, const BLOCK: usize, const PROBE: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
    min_transitions: u32,
) -> usize {
    const { assert!(BLOCK == 16 || BLOCK == 32) };
    assert!(axis < DIM, "axis {axis} out of range for dimension {DIM}");

    let Some(head) = pts.first_chunk::<PROBE>() else {
        return partition_fixed_scalar::<DIM>(pts, axis, value);
    };
    let Some(tail) = pts.last_chunk::<PROBE>() else {
        return partition_fixed_scalar::<DIM>(pts, axis, value);
    };

    let mut transitions = 0u32;
    let mut prev_l = head[0][axis] >= value;
    for p in &head[1..] {
        let cur = p[axis] >= value;
        transitions += u32::from(cur != prev_l);
        prev_l = cur;
    }
    let mut prev_r = tail[0][axis] >= value;
    for p in &tail[1..] {
        let cur = p[axis] >= value;
        transitions += u32::from(cur != prev_r);
        prev_r = cur;
    }
    if transitions < min_transitions {
        return partition_fixed_scalar::<DIM>(pts, axis, value);
    }

    let mut lo = 0usize;
    let mut hi = pts.len();
    let mut mask_l = 0u32;
    let mut mask_r = 0u32;

    while hi - lo >= 2 * BLOCK {
        let Some((left_block, rest)) = pts[lo..hi].split_first_chunk_mut::<BLOCK>() else {
            break;
        };
        let Some(right_block) = rest.last_chunk_mut::<BLOCK>() else {
            break;
        };

        if mask_l == 0 {
            let mut m = 0u32;
            for (i, p) in left_block.iter().enumerate() {
                m |= u32::from(p[axis] >= value) << i;
            }
            mask_l = m;
        }
        if mask_r == 0 {
            let mut m = 0u32;
            for (i, p) in right_block.iter().rev().enumerate() {
                m |= u32::from(p[axis] < value) << i;
            }
            mask_r = m;
        }

        while mask_l != 0 && mask_r != 0 {
            let li = (mask_l.trailing_zeros() as usize) & (BLOCK - 1);
            let ri = (BLOCK - 1) - ((mask_r.trailing_zeros() as usize) & (BLOCK - 1));
            std::mem::swap(&mut left_block[li], &mut right_block[ri]);
            mask_l &= mask_l - 1;
            mask_r &= mask_r - 1;
        }

        if mask_l == 0 {
            lo += BLOCK;
        }
        if mask_r == 0 {
            hi -= BLOCK;
        }
    }

    if mask_l != 0 {
        lo += mask_l.trailing_zeros() as usize;
    } else if mask_r != 0 {
        hi -= mask_r.trailing_zeros() as usize;
    }

    lo + partition_fixed_scalar::<DIM>(&mut pts[lo..hi], axis, value)
}

#[inline(never)]
fn partition_fixed_large<const DIM: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
) -> usize {
    // Adaptive two-ended partition (Edelkamp-Weiss / BlockQuicksort) for large
    // nodes (>= 128 points).
    //
    // Exact-permutation invariant (required for byte-identical KD-tree leaves):
    // the scalar two-ended scan pairs the i-th misplaced element from the left
    // (`>= value`, ascending) with the i-th misplaced element from the right
    // (`< value`, descending). Bit `i` of `mask_l` marks a misplaced element at
    // `lo + i` in `pts[lo..lo + BLOCK]`, and bit `i` of `mask_r` marks a
    // misplaced element at `hi - 1 - i` in `pts[hi - BLOCK..hi]`. Repeatedly
    // swapping `trailing_zeros()` pairs and clearing the lowest set bit
    // (`mask &= mask - 1`) preserves that exact 1-to-1 pairing in registers
    // without stack offset arrays; whenever a mask reaches zero, `lo` / `hi`
    // advances by `BLOCK`. On loop exit, at most one mask is non-zero, and
    // advancing `lo` (or `hi`) by `trailing_zeros()` places the scalar tail
    // exactly on the next unpaired element.
    //
    // Structured clouds with long monotone runs are already well predicted in
    // the scalar loop, where block offset buffers only add instructions. Sample
    // 8 points at each end (7 adjacent pairs per end, 14 transitions max):
    // structured runs have ~0..2 transitions, whereas unpredictable ~50/50
    // axes average 7.
    partition_fixed_block::<DIM, 32, 8>(pts, axis, value, MIN_BLOCK_TRANSITIONS)
}

#[inline(never)]
fn partition_fixed_medium<const DIM: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
) -> usize {
    // 16-element block counterpart of `partition_fixed_large` for `32..127`-point
    // nodes, gated by a 4+4-point end-transition probe (`6` adjacent pairs max).
    partition_fixed_block::<DIM, 16, 4>(pts, axis, value, MIN_MEDIUM_TRANSITIONS)
}

#[inline(never)]
fn partition_fixed_small<const DIM: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
) -> usize {
    // Single-pass `u32` bitmask exact-permutation partition for `12..31`-point
    // nodes, gated by 6 increasing sample points so monotone runs stay scalar.
    assert!(axis < DIM, "axis {axis} out of range for dimension {DIM}");
    let n = pts.len();
    debug_assert!((SMALL_NODE..MEDIUM_NODE).contains(&n));

    let s0 = pts[0][axis] >= value;
    let s1 = pts[1][axis] >= value;
    let s2 = pts[n / 3][axis] >= value;
    let s3 = pts[(2 * n) / 3][axis] >= value;
    let s4 = pts[n - 2][axis] >= value;
    let s5 = pts[n - 1][axis] >= value;
    let transitions = u32::from(s0 != s1)
        + u32::from(s1 != s2)
        + u32::from(s2 != s3)
        + u32::from(s3 != s4)
        + u32::from(s4 != s5);
    if transitions < MIN_SMALL_TRANSITIONS {
        return partition_fixed_scalar::<DIM>(pts, axis, value);
    }

    let mut ge_mask = 0u32;
    for (i, p) in pts.iter().enumerate() {
        ge_mask |= u32::from(p[axis] >= value) << i;
    }
    let k = n - ge_mask.count_ones() as usize;
    if k == 0 || k == n {
        return k;
    }
    let all_mask = u32::MAX >> (32 - n as u32);
    let left_mask = u32::MAX >> (32 - k as u32);
    let mut mask_l = ge_mask & left_mask;
    let mut mask_r = ((!ge_mask) & (all_mask ^ left_mask)) >> k;
    let (left, right) = pts.split_at_mut(k);
    while mask_l != 0 {
        let li = (mask_l.trailing_zeros() as usize) & 31;
        let ri = (31 - mask_r.leading_zeros() as usize) & 31;
        std::mem::swap(&mut left[li], &mut right[ri]);
        mask_l &= mask_l - 1;
        mask_r ^= 1u32 << ri;
    }
    k
}

#[cfg(feature = "encoder")]
fn count_splits_fixed<const DIM: usize>(pts: &[[u32; DIM]], splits: [u32; DIM]) -> [u32; DIM] {
    let mut counts = [0u32; DIM];
    for p in pts {
        for i in 0..DIM {
            counts[i] += u32::from(p[i] < splits[i]);
        }
    }
    counts
}

#[cfg(feature = "encoder")]
fn compute_masks_fixed<const DIM: usize>(data: &[u32], axis_or: &mut [u32], axis_and: &mut [u32]) {
    let mut or_acc = [0u32; DIM];
    let mut and_acc = [u32::MAX; DIM];
    for p in data.as_chunks::<DIM>().0 {
        for i in 0..DIM {
            or_acc[i] |= p[i];
            and_acc[i] &= p[i];
        }
    }
    axis_or[..DIM].copy_from_slice(&or_acc);
    axis_and[..DIM].copy_from_slice(&and_acc);
}

#[derive(Clone)]
pub struct PointDVector {
    data: Vec<u32>,
    num_points: usize,
    dimension: usize,
}

impl PointDVector {
    pub fn new(num_points: usize, dimension: usize) -> Self {
        Self {
            data: vec![0; num_points * dimension],
            num_points,
            dimension,
        }
    }

    pub fn num_points(&self) -> usize {
        self.num_points
    }

    pub fn dimension(&self) -> usize {
        self.dimension
    }

    pub fn point(&self, index: usize) -> &[u32] {
        let start = index * self.dimension;
        &self.data[start..start + self.dimension]
    }

    pub fn point_mut(&mut self, index: usize) -> &mut [u32] {
        let start = index * self.dimension;
        &mut self.data[start..start + self.dimension]
    }

    pub fn as_slice(&self) -> &[u32] {
        &self.data
    }

    pub fn as_mut_slice(&mut self) -> &mut [u32] {
        &mut self.data
    }

    /// Exchanges two points, all components at once: one split proves the
    /// two runs disjoint and both in range, where a swap per component would
    /// check both ends on every component.
    pub fn swap_points(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        let dim = self.dimension;
        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
        let (head, tail) = self.data.split_at_mut(hi * dim);
        head[lo * dim..][..dim].swap_with_slice(&mut tail[..dim]);
    }

    /// Partitions points in `[begin, end)` by `point[axis] < value`.
    /// Returns split index such that `[begin, split)` are `< value`.
    ///
    /// Which permutation this leaves is part of the bitstream, not an internal
    /// detail: a node holding one or two points writes their remaining bits in
    /// the order the partition left them, so two partitions that agree on the
    /// split index but not on the order produce different files carrying the
    /// same points. Upstream calls `std::partition`, whose permutation the
    /// standard does not specify -- but MSVC's STL and libstdc++ both implement
    /// the same classic two-ended scan, reproduced here: skip the leading
    /// elements that already belong, skip the trailing ones that do not, swap
    /// that pair, repeat.
    ///
    /// Only one column of the point array is ever read here, so the scans reach
    /// it directly rather than through [`point`](Self::point): slicing a whole
    /// point out and then indexing the axis asks two questions where the
    /// column entry is one, on the comparison this loop executes more often
    /// than anything else in a KD-tree encode.
    pub fn partition(&mut self, begin: usize, end: usize, axis: usize, value: u32) -> usize {
        with_fixed_dim!(
            self.dimension,
            |D| {
                let pts = &mut self.data.as_chunks_mut::<D>().0[begin..end];
                return begin + partition_fixed::<D>(pts, axis, value);
            },
            _ => {}
        );
        let stride = self.dimension;
        let mut first = begin;
        let mut last = end;
        loop {
            loop {
                if first == last {
                    return first;
                }
                if self.data[first * stride + axis] >= value {
                    break;
                }
                first += 1;
            }
            loop {
                // `last > first >= 0` here, so this cannot underflow.
                last -= 1;
                if first == last {
                    return first;
                }
                if self.data[last * stride + axis] < value {
                    break;
                }
            }
            self.swap_points(first, last);
            first += 1;
        }
    }
}

#[cfg(feature = "encoder")]
enum NumbersEncoder {
    Direct(DirectBitEncoder),
    RAns(RAnsBitEncoder),
    Folded(FoldedBit32Encoder),
}

#[cfg(feature = "encoder")]
impl NumbersEncoder {
    fn start_encoding(&mut self) {
        match self {
            NumbersEncoder::Direct(e) => e.start_encoding(),
            NumbersEncoder::RAns(e) => e.start_encoding(),
            NumbersEncoder::Folded(e) => e.start_encoding(),
        }
    }

    fn encode_least_significant_bits32(&mut self, nbits: u32, value: u32) {
        match self {
            NumbersEncoder::Direct(e) => e.encode_least_significant_bits32(nbits, value),
            NumbersEncoder::RAns(e) => e.encode_least_significant_bits32(nbits, value),
            NumbersEncoder::Folded(e) => e.encode_least_significant_bits32(nbits, value),
        }
    }

    fn end_encoding(&mut self, target_buffer: &mut EncoderBuffer) {
        match self {
            NumbersEncoder::Direct(e) => e.end_encoding(target_buffer),
            NumbersEncoder::RAns(e) => e.end_encoding(target_buffer),
            NumbersEncoder::Folded(e) => e.end_encoding(target_buffer),
        }
    }
}

#[cfg(feature = "encoder")]
pub struct DynamicIntegerPointsKdTreeEncoder {
    compression_level: u8,
    bit_length: u32,
    dimension: u32,
    deviations: Vec<u32>,
    num_remaining_bits: Vec<u32>,
    splits: Vec<u32>,
    axis_or: Vec<u32>,
    axis_and: Vec<u32>,
    all_fit_in_bit_length: bool,
    /// The node being encoded: its base, then its levels, `dimension` each.
    row: Vec<u32>,
    undo: Vec<SplitUndo>,
    numbers_encoder: NumbersEncoder,
    remaining_bits_encoder: DirectBitEncoder,
    axis_encoder: DirectBitEncoder,
    half_encoder: DirectBitEncoder,
}

#[cfg(feature = "encoder")]
impl DynamicIntegerPointsKdTreeEncoder {
    pub fn new(compression_level: u8, dimension: u32) -> Self {
        assert!(compression_level <= 6);

        let numbers_encoder = match compression_level {
            0 | 1 => NumbersEncoder::Direct(DirectBitEncoder::new()),
            2 | 3 => NumbersEncoder::RAns(RAnsBitEncoder::new()),
            4..=6 => NumbersEncoder::Folded(FoldedBit32Encoder::new()),
            _ => unreachable!(),
        };

        Self {
            compression_level,
            bit_length: 0,
            dimension,
            deviations: vec![0; dimension as usize],
            num_remaining_bits: vec![0; dimension as usize],
            splits: vec![0; dimension as usize],
            axis_or: vec![u32::MAX; dimension as usize],
            axis_and: vec![0; dimension as usize],
            all_fit_in_bit_length: false,
            row: Vec::new(),
            undo: Vec::new(),
            numbers_encoder,
            remaining_bits_encoder: DirectBitEncoder::new(),
            axis_encoder: DirectBitEncoder::new(),
            half_encoder: DirectBitEncoder::new(),
        }
    }

    fn compute_axis_masks_raw(&mut self, points: &PointDVector) {
        let dim = self.dimension as usize;
        self.axis_or.fill(0);
        self.axis_and.fill(u32::MAX);
        if dim == 0 || points.num_points() == 0 {
            return;
        }
        with_fixed_dim!(
            dim,
            |D| compute_masks_fixed::<D>(points.as_slice(), &mut self.axis_or, &mut self.axis_and),
            _ => {
                for point in points.as_slice().chunks_exact(dim) {
                    for i in 0..dim {
                        let v = point[i];
                        self.axis_or[i] |= v;
                        self.axis_and[i] &= v;
                    }
                }
            }
        );
    }

    fn compute_axis_masks(&mut self, points: &PointDVector, bit_length: u32) {
        self.compute_axis_masks_raw(points);
        if self.dimension == 0 || points.num_points() == 0 {
            self.all_fit_in_bit_length = true;
            return;
        }
        let high_bits_mask = if bit_length < 32 {
            !((1u32 << bit_length) - 1)
        } else {
            0
        };
        self.all_fit_in_bit_length = self
            .axis_or
            .iter()
            .all(|&mask| (mask & high_bits_mask) == 0);
    }

    /// Encodes `points`, deriving `bit_length` from the same single-pass OR/AND
    /// scan that computes `axis_or` and `axis_and`.
    pub(crate) fn encode_points_auto_bits(
        &mut self,
        points: &mut PointDVector,
        buffer: &mut EncoderBuffer,
    ) {
        self.compute_axis_masks_raw(points);
        let max_or = self.axis_or.iter().copied().fold(0u32, |acc, v| acc | v);
        // The widest coordinate sets `bit_length`, so every axis fits in it.
        self.all_fit_in_bit_length = true;
        self.bit_length = 32 - max_or.leading_zeros();
        buffer.encode_u32(self.bit_length);
        buffer.encode_u32(points.num_points() as u32);
        if points.num_points() != 0 {
            self.encode_streams(points, buffer);
        }
    }

    /// Encodes `points`, whose coordinates fit in `bit_length` bits.
    ///
    /// # Panics
    ///
    /// If `bit_length` is over 32, which no `u32` coordinate needs and the
    /// decoder rejects.
    pub fn encode_points(
        &mut self,
        points: &mut PointDVector,
        bit_length: u32,
        buffer: &mut EncoderBuffer,
    ) {
        assert!(bit_length <= 32, "bit_length {bit_length} is over 32");
        self.bit_length = bit_length;
        buffer.encode_u32(self.bit_length);
        buffer.encode_u32(points.num_points() as u32);
        if points.num_points() == 0 {
            return;
        }

        self.compute_axis_masks(points, bit_length);
        self.encode_streams(points, buffer);
    }

    /// Encodes the tree of a non-empty `points` once `bit_length` and the axis
    /// masks are set, then flushes the four streams into `buffer`.
    fn encode_streams(&mut self, points: &mut PointDVector, buffer: &mut EncoderBuffer) {
        self.numbers_encoder.start_encoding();
        self.remaining_bits_encoder.start_encoding();
        self.axis_encoder.start_encoding();
        self.half_encoder.start_encoding();

        self.encode_internal(points);

        self.numbers_encoder.end_encoding(buffer);
        self.remaining_bits_encoder.end_encoding(buffer);
        self.axis_encoder.end_encoding(buffer);
        self.half_encoder.end_encoding(buffer);
    }

    // Kept out-of-line so `encode_walk_fixed` stays compact and avoids
    // spilling its hot stack-walk registers on the common `size < 64` path.
    #[inline(never)]
    fn best_axis_fixed<const DIM: usize>(
        &self,
        points: &PointDVector,
        begin: usize,
        end: usize,
        old_base: &[u32],
        levels: &[u32],
    ) -> u32 {
        let size = (end - begin) as u32;
        let mut rem = [0u32; DIM];
        let mut split = [0u32; DIM];
        let mut any_remaining = false;
        let mut first_const: Option<usize> = None;

        for i in 0..DIM {
            let r = self.bit_length - levels[i];
            rem[i] = r;
            if r > 0 {
                any_remaining = true;
                let bit = 1u32 << (r - 1);
                if first_const.is_none()
                    && bit_is_constant(
                        self.all_fit_in_bit_length,
                        self.axis_or[i],
                        self.axis_and[i],
                        bit,
                    )
                {
                    first_const = Some(i);
                }
                split[i] = old_base[i] + bit;
            }
        }

        if !any_remaining || first_const == Some(0) || begin == end {
            return 0;
        }

        let pts = &points.as_slice().as_chunks::<DIM>().0[begin..end];
        if let Some(fc) = first_const {
            let mut active_mask = 0u32;
            for i in 0..fc {
                if rem[i] != 0 {
                    active_mask |= 1u32 << i;
                }
            }
            if active_mask == 0 {
                return fc as u32;
            }
            let n = pts.len();
            if n >= 8 {
                let mut seen_lt = 0u32;
                let mut seen_ge = 0u32;
                for idx in [0, 1, n / 4, n / 2 - 1, n / 2, (3 * n) / 4, n - 2, n - 1] {
                    let p = &pts[idx];
                    for i in 0..fc {
                        let bit = 1u32 << i;
                        let is_lt = p[i] < split[i];
                        seen_lt |= if is_lt { bit } else { 0 };
                        seen_ge |= if is_lt { 0 } else { bit };
                    }
                }
                if (seen_lt & seen_ge & active_mask) == active_mask {
                    return fc as u32;
                }
            }
        }

        let counts = if first_const == Some(1) {
            let s0 = split[0];
            let mut c0 = 0u32;
            for p in pts {
                c0 += u32::from(p[0] < s0);
            }
            let mut arr = [0u32; DIM];
            arr[0] = c0;
            arr
        } else {
            count_splits_fixed::<DIM>(pts, split)
        };

        let limit = first_const.map_or(DIM, |fc| fc + 1);
        let mut max_value = 0u32;
        let mut best_axis = 0u32;
        for i in 0..limit {
            if rem[i] != 0 {
                let dev = if first_const == Some(i) {
                    size
                } else {
                    let cnt = counts[i];
                    cnt.max(size - cnt)
                };
                if dev > max_value {
                    max_value = dev;
                    best_axis = i as u32;
                }
            }
        }
        best_axis
    }

    fn get_and_encode_axis(
        &mut self,
        points: &PointDVector,
        begin: usize,
        end: usize,
        old_base: &[u32],
        levels: &[u32],
        last_axis: u32,
    ) -> u32 {
        if self.compression_level != 6 {
            return increment_mod(last_axis, self.dimension);
        }

        let size = (end - begin) as u32;
        debug_assert!(size != 0);

        if size < 64 {
            return shallowest_axis(levels);
        }

        let dim = self.dimension as usize;
        let mut any_remaining = false;
        let mut first_const: Option<usize> = None;
        for i in 0..dim {
            self.deviations[i] = 0;
            let rem = self.bit_length - levels[i];
            self.num_remaining_bits[i] = rem;
            if rem > 0 {
                let bit = 1u32 << (rem - 1);
                let cb = bit_is_constant(
                    self.all_fit_in_bit_length,
                    self.axis_or[i],
                    self.axis_and[i],
                    bit,
                );
                if cb && first_const.is_none() {
                    first_const = Some(i);
                }
                self.splits[i] = old_base[i] + bit;
                any_remaining = true;
            } else {
                self.splits[i] = 0;
            }
        }
        let best_axis = if !any_remaining || first_const == Some(0) {
            0
        } else {
            if dim > 0 {
                let slice = &points.as_slice()[begin * dim..end * dim];
                for point in slice.chunks_exact(dim) {
                    for ((&coord, &split), cnt) in point
                        .iter()
                        .zip(self.splits.iter())
                        .zip(self.deviations.iter_mut())
                    {
                        *cnt += u32::from(coord < split);
                    }
                }
                for i in 0..dim {
                    if self.num_remaining_bits[i] > 0 {
                        let cnt = self.deviations[i];
                        self.deviations[i] = cnt.max(size - cnt);
                    } else {
                        self.deviations[i] = 0;
                    }
                }
            }

            let mut max_value = 0u32;
            let mut best = 0u32;
            for i in 0..dim {
                if self.num_remaining_bits[i] != 0 && self.deviations[i] > max_value {
                    max_value = self.deviations[i];
                    best = i as u32;
                }
            }
            best
        };

        self.axis_encoder
            .encode_least_significant_bits32(4, best_axis);
        best_axis
    }

    fn encode_number(&mut self, nbits: u32, value: u32) {
        self.numbers_encoder
            .encode_least_significant_bits32(nbits, value);
    }

    /// Kept out of line: inlining it into `encode_walk_fixed`, its only
    /// caller, grows the walk's per-node path for a body that runs once per
    /// leaf.
    #[inline(never)]
    fn encode_leaf_fixed<const DIM: usize>(
        &mut self,
        points: &PointDVector,
        begin: usize,
        end: usize,
        axis_start: usize,
        levels: &[u32; DIM],
    ) {
        let (nbits, total_bits) = leaf_widths(self.bit_length, levels);
        debug_assert!(total_bits > 0);
        let pts = &points.as_slice().as_chunks::<DIM>().0[begin..end];
        if total_bits <= 64 {
            self.remaining_bits_encoder.batch(|b| {
                for pt in pts {
                    let mut acc = 0u64;
                    let mut j = axis_start;
                    for _ in 0..DIM {
                        let nb = nbits[j];
                        let mask = ((1u64 << nb) - 1) as u32;
                        acc = (acc << nb) | u64::from(pt[j] & mask);
                        j = next_axis::<DIM>(j);
                    }
                    if total_bits <= 32 {
                        b.encode_bits(total_bits, acc as u32);
                    } else {
                        let low_bits = total_bits - 32;
                        b.encode_bits(32, (acc >> low_bits) as u32);
                        b.encode_bits(low_bits, acc as u32);
                    }
                }
            });
            return;
        }
        self.remaining_bits_encoder.batch(|b| {
            for pt in pts {
                let mut j = axis_start;
                for _ in 0..DIM {
                    let nb = nbits[j];
                    if nb != 0 {
                        b.encode_bits(nb, pt[j]);
                    }
                    j = next_axis::<DIM>(j);
                }
            }
        });
    }

    fn encode_internal(&mut self, points: &mut PointDVector) {
        with_fixed_dim!(
            self.dimension,
            |D| self.encode_walk_fixed::<D>(points),
            _ => {
                // The row and the log live on `self` so their allocations outlast
                // one call, and are taken out for the walk so the coders can borrow
                // `self` while the row is read.
                let mut row = std::mem::take(&mut self.row);
                let mut undo = std::mem::take(&mut self.undo);
                self.encode_walk(points, &mut row, &mut undo);
                self.row = row;
                self.undo = undo;
            }
        );
    }

    /// Specialized `DIM`-known DFS encoder walk for `dim = 3..=8`.
    ///
    /// Defines the bitstream order for `dim = 3..=8` and must remain
    /// byte-identical to [`Self::encode_walk`] (enforced by
    /// `fixed_walks_match_generic_walks_byte_and_order_for_dim_3_to_8`).
    fn encode_walk_fixed<const DIM: usize>(&mut self, points: &mut PointDVector) {
        #[derive(Clone, Copy)]
        struct FixedFrame<const DIM: usize> {
            begin: usize,
            end: usize,
            last_axis: u32,
            base: [u32; DIM],
            levels: [u32; DIM],
        }

        // A frame is pushed only for a split with two halves, and the frames on
        // the stack lie at increasing depths of one path, so there are never
        // more than the tree is deep, `DIM * bit_length`. Each also holds a
        // point of its own that no other frame and the current node hold, so
        // there are never more than `num_points - 1` either.
        let max_frames =
            (DIM * self.bit_length as usize).min(points.num_points().saturating_sub(1));
        let mut stack: Vec<FixedFrame<DIM>> = Vec::with_capacity(max_frames);
        let mut cur = FixedFrame {
            begin: 0,
            end: points.num_points(),
            last_axis: 0,
            base: [0; DIM],
            levels: [0; DIM],
        };

        loop {
            let axis = if self.compression_level != 6 {
                increment_mod(cur.last_axis, DIM as u32)
            } else if cur.end - cur.begin < 64 {
                shallowest_axis(&cur.levels)
            } else {
                let best_axis =
                    self.best_axis_fixed::<DIM>(points, cur.begin, cur.end, &cur.base, &cur.levels);
                self.axis_encoder
                    .encode_least_significant_bits32(4, best_axis);
                best_axis
            };
            let axis_index = axis as usize;
            let level = cur.levels[axis_index];
            let num_remaining_points = (cur.end - cur.begin) as u32;

            if (self.bit_length - level) == 0 {
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
                continue;
            }

            if num_remaining_points <= 2 {
                self.encode_leaf_fixed::<DIM>(points, cur.begin, cur.end, axis_index, &cur.levels);
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
                continue;
            }

            let num_remaining_bits = self.bit_length - level;
            let modifier = 1u32 << (num_remaining_bits - 1);
            let new_base_axis_value = cur.base[axis_index] + modifier;

            let split = if self.all_fit_in_bit_length && (self.axis_or[axis_index] & modifier) == 0
            {
                cur.end
            } else if self.all_fit_in_bit_length && (self.axis_and[axis_index] & modifier) != 0 {
                cur.begin
            } else {
                let slice = &mut points.as_mut_slice().as_chunks_mut::<DIM>().0[cur.begin..cur.end];
                cur.begin + partition_fixed::<DIM>(slice, axis_index, new_base_axis_value)
            };

            let required_bits = most_significant_bit(num_remaining_points);
            let first_half = (split - cur.begin) as u32;
            let second_half = (cur.end - split) as u32;
            let left = first_half < second_half;

            if first_half != second_half {
                self.half_encoder.encode_bit(left);
            }

            let num_val = num_remaining_points / 2 - first_half.min(second_half);
            if let NumbersEncoder::Folded(f) = &mut self.numbers_encoder {
                f.encode_least_significant_bits32(required_bits, num_val);
            } else {
                self.encode_number(required_bits, num_val);
            }

            let mut child_levels = cur.levels;
            child_levels[axis_index] += 1;

            if split != cur.begin {
                if split != cur.end {
                    stack.push(FixedFrame {
                        begin: cur.begin,
                        end: split,
                        last_axis: axis,
                        base: cur.base,
                        levels: child_levels,
                    });
                    cur.begin = split;
                    cur.last_axis = axis;
                    cur.levels = child_levels;
                    cur.base[axis_index] = new_base_axis_value;
                } else {
                    cur.end = split;
                    cur.last_axis = axis;
                    cur.levels = child_levels;
                }
            } else if split != cur.end {
                cur.begin = split;
                cur.last_axis = axis;
                cur.levels = child_levels;
                cur.base[axis_index] = new_base_axis_value;
            } else {
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
            }
        }
    }

    /// Walks the tree depth first on one row, as the decoder's `decode_walk`
    /// does and for the same reason: a row per level is quadratic in the
    /// dimension, since the tree can be `32 * dimension` levels deep. A split
    /// at depth `d` raises one level in the row of `d`, and the row of `d + 1`
    /// is that row with one more base bit set, so the row of any pending node
    /// is the current row with the splits below it taken back. Pending nodes
    /// are never deeper than the node just encoded, which is what lets the
    /// log be unwound from its end.
    fn encode_walk(
        &mut self,
        points: &mut PointDVector,
        row: &mut Vec<u32>,
        undo: &mut Vec<SplitUndo>,
    ) {
        #[derive(Clone, Copy)]
        struct Status {
            begin: usize,
            end: usize,
            last_axis: u32,
            depth: u32,
        }

        let dimension = self.dimension as usize;
        row.clear();
        row.resize(2 * dimension, 0);
        undo.clear();
        let mut depth = 0u32;

        let mut stack: Vec<Status> = Vec::new();
        stack.push(Status {
            begin: 0,
            end: points.num_points(),
            last_axis: 0,
            depth: 0,
        });

        while let Some(status) = stack.pop() {
            let begin = status.begin;
            let end = status.end;
            let last_axis = status.last_axis;

            if status.depth != depth {
                debug_assert!(status.depth < depth);
                while let Some(&split) = undo.last() {
                    if split.depth < status.depth {
                        break;
                    }
                    let axis = split.axis as usize;
                    row[axis] = split.old_base;
                    if split.depth == status.depth {
                        // The node's own split, whose level stays raised.
                        break;
                    }
                    row[dimension + axis] = split.old_level;
                    undo.pop();
                }
                depth = status.depth;
            }
            let (base, levels) = row.split_at_mut(dimension);

            let axis = self.get_and_encode_axis(points, begin, end, base, levels, last_axis);
            let level = levels[axis as usize];
            let num_remaining_points = (end - begin) as u32;

            if (self.bit_length - level) == 0 {
                continue;
            }

            if num_remaining_points <= 2 {
                let axis_start = axis as usize;
                for p in begin..end {
                    let point = points.point(p);
                    for axis_j in (axis_start..dimension).chain(0..axis_start) {
                        let num_bits = self.bit_length - levels[axis_j];
                        if num_bits != 0 {
                            self.remaining_bits_encoder
                                .encode_least_significant_bits32(num_bits, point[axis_j]);
                        }
                    }
                }
                continue;
            }

            let num_remaining_bits = self.bit_length - level;
            let modifier = 1u32 << (num_remaining_bits - 1);
            let axis_index = axis as usize;
            let new_base_axis_value = base[axis_index] + modifier;

            let split = if self.all_fit_in_bit_length && (self.axis_or[axis_index] & modifier) == 0
            {
                end
            } else if self.all_fit_in_bit_length && (self.axis_and[axis_index] & modifier) != 0 {
                begin
            } else {
                points.partition(begin, end, axis_index, new_base_axis_value)
            };

            let required_bits = most_significant_bit(num_remaining_points);
            let first_half = (split - begin) as u32;
            let second_half = (end - split) as u32;
            let left = first_half < second_half;

            if first_half != second_half {
                self.half_encoder.encode_bit(left);
            }

            if left {
                self.encode_number(required_bits, num_remaining_points / 2 - first_half);
            } else {
                self.encode_number(required_bits, num_remaining_points / 2 - second_half);
            }

            // Both halves see the split axis one level deeper. The first half
            // stays at this depth and keeps the base, the second goes one
            // deeper with the split bit set in its base.
            undo.push(SplitUndo {
                depth,
                axis,
                old_level: levels[axis_index],
                old_base: base[axis_index],
            });
            levels[axis_index] += 1;
            base[axis_index] = new_base_axis_value;

            if split != begin {
                stack.push(Status {
                    begin,
                    end: split,
                    last_axis: axis,
                    depth,
                });
            }
            if split != end {
                stack.push(Status {
                    begin: split,
                    end,
                    last_axis: axis,
                    depth: depth + 1,
                });
            }
            depth += 1;
        }
    }
}

#[cfg(feature = "decoder")]
enum NumbersDecoder<'a> {
    Direct(DirectBitDecoder),
    RAns(RAnsBitDecoder<'a>),
    Folded(FoldedBit32Decoder<'a>),
}

#[cfg(feature = "decoder")]
impl<'a> NumbersDecoder<'a> {
    fn start_decoding(&mut self, buffer: &mut DecoderBuffer<'a>) -> bool {
        match self {
            NumbersDecoder::Direct(d) => d.start_decoding(buffer),
            NumbersDecoder::RAns(d) => d.start_decoding(buffer),
            NumbersDecoder::Folded(d) => d.start_decoding(buffer),
        }
    }

    fn decode_least_significant_bits32(&mut self, nbits: u32, value: &mut u32) -> bool {
        match self {
            NumbersDecoder::Direct(d) => d.decode_least_significant_bits32(nbits, value),
            NumbersDecoder::RAns(d) => d.decode_least_significant_bits32(nbits as i32, value),
            NumbersDecoder::Folded(d) => d.decode_least_significant_bits32(nbits, value),
        }
    }

    fn end_decoding(&mut self) {
        match self {
            NumbersDecoder::Direct(d) => d.end_decoding(),
            NumbersDecoder::RAns(d) => d.end_decoding(),
            NumbersDecoder::Folded(d) => d.end_decoding(),
        }
    }
}

#[cfg(feature = "decoder")]
pub struct DynamicIntegerPointsKdTreeDecoder<'a> {
    compression_level: u8,
    bit_length: u32,
    num_points: u32,
    num_decoded_points: u32,
    dimension: u32,
    /// The base and levels of the node being decoded, `dimension` values
    /// each, in that order.
    row: Vec<u32>,
    /// What the splits on the walk's current path changed in `row`, deepest
    /// last.
    undo: Vec<SplitUndo>,
    numbers_decoder: NumbersDecoder<'a>,
    remaining_bits_decoder: DirectBitDecoder,
    axis_decoder: DirectBitDecoder,
    half_decoder: DirectBitDecoder,
}

#[cfg(feature = "decoder")]
impl<'a> DynamicIntegerPointsKdTreeDecoder<'a> {
    /// Builds the decoder. Nothing here is sized by `dimension`, which the
    /// stream picks at five bytes per attribute. The walk allocates its row
    /// when it starts.
    pub fn new(compression_level: u8, dimension: u32) -> Self {
        assert!(compression_level <= 6);
        let numbers_decoder = match compression_level {
            0 | 1 => NumbersDecoder::Direct(DirectBitDecoder::new()),
            2 | 3 => NumbersDecoder::RAns(RAnsBitDecoder::new()),
            4..=6 => NumbersDecoder::Folded(FoldedBit32Decoder::new()),
            _ => unreachable!(),
        };
        Self {
            compression_level,
            bit_length: 0,
            num_points: 0,
            num_decoded_points: 0,
            dimension,
            row: Vec::new(),
            undo: Vec::new(),
            numbers_decoder,
            remaining_bits_decoder: DirectBitDecoder::new(),
            axis_decoder: DirectBitDecoder::new(),
            half_decoder: DirectBitDecoder::new(),
        }
    }

    pub fn num_decoded_points(&self) -> u32 {
        self.num_decoded_points
    }

    pub fn decode_points(
        &mut self,
        buffer: &mut DecoderBuffer<'a>,
        oit_max_points: u32,
    ) -> Result<Vec<u32>, DracoError> {
        self.bit_length = buffer
            .decode_u32()
            .map_err(|_| DracoError::buffer("Buffer ran out reading the KD-tree bit length"))?;
        if self.bit_length > 32 {
            return Err(DracoError::general(format!(
                "KD-tree bit length {} above the 32 a u32 coordinate holds",
                self.bit_length
            )));
        }
        self.num_points = buffer
            .decode_u32()
            .map_err(|_| DracoError::buffer("Buffer ran out reading the KD-tree point count"))?;
        if self.num_points == 0 {
            self.num_decoded_points = 0;
            return Ok(Vec::new());
        }
        if self.num_points > oit_max_points {
            return Err(DracoError::general(format!(
                "KD-tree declares {} points against the {oit_max_points} the header allows",
                self.num_points
            )));
        }

        self.num_decoded_points = 0;

        for (name, started) in [
            ("numbers", self.numbers_decoder.start_decoding(buffer)),
            (
                "remaining bits",
                self.remaining_bits_decoder.start_decoding(buffer),
            ),
            ("axis", self.axis_decoder.start_decoding(buffer)),
            ("half", self.half_decoder.start_decoding(buffer)),
        ] {
            if !started {
                return Err(DracoError::general(format!(
                    "Failed to start the KD-tree's {name} decoder"
                )));
            }
        }

        let out_len = (self.num_points as usize)
            .checked_mul(self.dimension as usize)
            .ok_or_else(|| {
                DracoError::general("KD-tree point count times dimension overflows a usize")
            })?;
        let mut out: Vec<u32> = Vec::new();
        // Reserved against the input, not against the count the stream declares:
        // `decode_internal` appends, so everything past this arrives on points
        // that were actually decoded -- except a constant run, which reads
        // nothing and reserves the rest of the declared output itself (see
        // `reserve_constant_run`). Eight values per remaining byte is the
        // same allowance the symbol decoders take, and it leaves a header
        // naming millions of points in a few kilobytes reserving kilobytes.
        let reserve = out_len.min(buffer.remaining_size().saturating_mul(8));
        out.try_reserve(reserve)
            .map_err(|_| DracoError::allocation_exceeds_input(reserve * 4, buffer.size()))?;
        if !self.decode_internal(self.num_points, &mut out) {
            let decoded_points = if self.dimension > 0 {
                out.len() / self.dimension as usize
            } else {
                self.num_decoded_points as usize
            };
            return Err(DracoError::general(format!(
                "KD-tree traversal failed after {} of {} points",
                decoded_points, self.num_points
            )));
        }

        self.numbers_decoder.end_decoding();
        self.remaining_bits_decoder.end_decoding();
        self.axis_decoder.end_decoding();
        self.half_decoder.end_decoding();

        Ok(out)
    }

    fn get_axis(
        &mut self,
        num_remaining_points: u32,
        levels: &[u32],
        last_axis: u32,
    ) -> Option<u32> {
        if self.compression_level != 6 {
            return Some(increment_mod(last_axis, self.dimension));
        }

        let best_axis = if num_remaining_points < 64 {
            shallowest_axis(levels)
        } else {
            let mut v = 0u32;
            if !self.axis_decoder.decode_least_significant_bits32(4, &mut v) {
                return None;
            }
            v
        };
        Some(best_axis)
    }

    fn decode_number(&mut self, nbits: u32, value: &mut u32) -> bool {
        self.numbers_decoder
            .decode_least_significant_bits32(nbits, value)
    }

    fn decode_leaf_fixed<const DIM: usize>(
        &mut self,
        num_remaining_points: u32,
        axis: usize,
        base: &[u32; DIM],
        levels: &[u32; DIM],
        out: &mut Vec<u32>,
    ) -> bool {
        let (nbits, total_bits) = leaf_widths(self.bit_length, levels);
        debug_assert!(total_bits > 0);
        if total_bits <= 32 {
            if !self.remaining_bits_decoder.decode_leaf_rotated_32(
                num_remaining_points,
                axis,
                &nbits,
                total_bits,
                base,
                out,
            ) {
                return false;
            }
            self.num_decoded_points += num_remaining_points;
            return true;
        }
        if total_bits <= 64 {
            if !self.remaining_bits_decoder.decode_leaf_rotated_64(
                num_remaining_points,
                axis,
                &nbits,
                total_bits,
                base,
                out,
            ) {
                return false;
            }
            self.num_decoded_points += num_remaining_points;
            return true;
        }
        let ok = self.remaining_bits_decoder.batch_read(|b| {
            for _ in 0..num_remaining_points {
                let mut pt = [0u32; DIM];
                let mut j = axis;
                for _ in 0..DIM {
                    let nb = nbits[j];
                    let mut value = 0u32;
                    if nb != 0 && !b.read_bits(nb, &mut value) {
                        return false;
                    }
                    pt[j] = value | base[j];
                    j = next_axis::<DIM>(j);
                }
                out.extend_from_slice(&pt);
            }
            true
        });
        if ok {
            self.num_decoded_points += num_remaining_points;
        }
        ok
    }

    fn decode_internal(&mut self, num_points: u32, out: &mut Vec<u32>) -> bool {
        with_fixed_dim!(
            self.dimension,
            |D| self.decode_walk_fixed::<D>(num_points, out),
            _ => {
                // The row and its undo log move out of `self` for the duration of
                // the walk so the node's base and levels can be read in place while
                // the decoders take `&mut self`.
                let mut row = std::mem::take(&mut self.row);
                let mut undo = std::mem::take(&mut self.undo);
                let ok = self.decode_walk(num_points, out, &mut row, &mut undo);
                self.row = row;
                self.undo = undo;
                ok
            }
        )
    }

    /// Specialized `DIM`-known DFS decoder walk for `dim = 3..=8`.
    ///
    /// Must remain traversal-order-identical to [`Self::decode_walk`]
    /// (enforced by `fixed_walks_match_generic_walks_byte_and_order_for_dim_3_to_8`).
    /// The `debug_assert!` checks inside the split arithmetic rely on the
    /// explicit `if first_half < number { return false; }` guard immediately
    /// before `first_half -= number` and `second_half = num_remaining_points - first_half`.
    fn decode_walk_fixed<const DIM: usize>(&mut self, num_points: u32, out: &mut Vec<u32>) -> bool {
        #[derive(Clone, Copy)]
        struct DecodeFixedFrame<const DIM: usize> {
            num_remaining_points: u32,
            last_axis: u32,
            base: [u32; DIM],
            levels: [u32; DIM],
        }

        // As in `encode_walk_fixed`, the stack never holds more frames than the
        // tree is deep, `DIM * bit_length` with `bit_length <= 32` checked, nor
        // more than `num_points - 1`. The second bound only shrinks the first:
        // `num_points` comes from the stream.
        let max_frames =
            (DIM * self.bit_length as usize).min(num_points.saturating_sub(1) as usize);
        let mut stack: Vec<DecodeFixedFrame<DIM>> = Vec::with_capacity(max_frames);
        let mut cur = DecodeFixedFrame {
            num_remaining_points: num_points,
            last_axis: 0,
            base: [0; DIM],
            levels: [0; DIM],
        };

        loop {
            let num_remaining_points = cur.num_remaining_points;
            // A split's two halves sum to its points, whatever the stream
            // says, so no node holds more than the root.
            debug_assert!(num_remaining_points <= num_points);

            // Only the 4-bit bitstream axis read (`cl == 6 && size >= 64`) can
            // yield an out-of-range axis; the other two paths return `< DIM`.
            let axis = if self.compression_level != 6 {
                increment_mod(cur.last_axis, DIM as u32)
            } else if num_remaining_points < 64 {
                shallowest_axis(&cur.levels)
            } else {
                let mut best_axis = 0u32;
                if !self
                    .axis_decoder
                    .decode_least_significant_bits32(4, &mut best_axis)
                    || (best_axis as usize) >= DIM
                {
                    return false;
                }
                best_axis
            };
            let axis_idx = axis as usize;

            let level = cur.levels[axis_idx];
            if (self.bit_length - level) == 0 {
                let run_len = num_remaining_points as usize * DIM;
                let total_len = self.num_points as usize * DIM;
                if !reserve_constant_run(out, total_len, run_len) {
                    return false;
                }
                for _ in 0..num_remaining_points {
                    out.extend_from_slice(&cur.base);
                    self.num_decoded_points += 1;
                }
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
                continue;
            }

            if num_remaining_points <= 2 {
                if !self.decode_leaf_fixed::<DIM>(
                    num_remaining_points,
                    axis_idx,
                    &cur.base,
                    &cur.levels,
                    out,
                ) {
                    return false;
                }
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
                continue;
            }

            // Points are written only by leaves, the leaves split the points
            // without overlap, and the count starts at zero for this walk.
            debug_assert!(self.num_decoded_points <= self.num_points);

            let num_remaining_bits = self.bit_length - level;
            let modifier = 1u32 << (num_remaining_bits - 1);

            let incoming_bits = most_significant_bit(num_remaining_points);
            let mut number = 0u32;
            let dec_ok = if let NumbersDecoder::Folded(f) = &mut self.numbers_decoder {
                f.decode_least_significant_bits32(incoming_bits, &mut number)
            } else {
                self.decode_number(incoming_bits, &mut number)
            };
            if !dec_ok {
                return false;
            }

            let mut first_half = num_remaining_points / 2;
            if first_half < number {
                return false;
            }
            first_half -= number;
            let mut second_half = num_remaining_points - first_half;

            if first_half != second_half {
                let Some(keep_order) = self.half_decoder.decode_next_bit() else {
                    return false;
                };
                if !keep_order {
                    std::mem::swap(&mut first_half, &mut second_half);
                }
            }

            cur.levels[axis_idx] += 1;
            cur.last_axis = axis;

            if first_half != 0 {
                if second_half != 0 {
                    stack.push(DecodeFixedFrame {
                        num_remaining_points: first_half,
                        last_axis: axis,
                        base: cur.base,
                        levels: cur.levels,
                    });
                    cur.num_remaining_points = second_half;
                    cur.base[axis_idx] += modifier;
                } else {
                    cur.num_remaining_points = first_half;
                }
            } else if second_half != 0 {
                cur.num_remaining_points = second_half;
                cur.base[axis_idx] += modifier;
            } else {
                let Some(next) = stack.pop() else {
                    break;
                };
                cur = next;
            }
        }

        true
    }

    /// Walks the tree depth first, keeping one row for the node being decoded.
    ///
    /// The tree can be `32 * dimension` levels deep, and a row per level is
    /// quadratic in the dimension even for a stream that reaches that depth
    /// legitimately: three equal points of 2048 components encode to about
    /// 8 KB and reach depth 65,536. A split at depth `d` raises one level in
    /// the row of `d`, and the row of `d + 1` is that row with one more base
    /// bit set. So the row of any node on the current path is the current row
    /// with the splits below it taken back. The walk logs each split with its
    /// depth, and on reaching a node at depth `t` it undoes the splits deeper
    /// than `t` and the base bit of the last split at `t`.
    ///
    /// That is enough because the pending nodes are never deeper than the
    /// node just decoded. A split at depth `d` takes its node off the top of
    /// the stack, where everything below is shallower than `d`, and pushes
    /// its halves at `d` and `d + 1`. So the depths on the stack strictly
    /// increase towards its top, and a node is reached only after everything
    /// deeper than it has been decoded. It also means a node at the current
    /// depth can only be the second half of the split just made, whose row is
    /// already the current one.
    fn decode_walk(
        &mut self,
        num_points: u32,
        out: &mut Vec<u32>,
        row: &mut Vec<u32>,
        undo: &mut Vec<SplitUndo>,
    ) -> bool {
        #[derive(Clone, Copy)]
        struct Status {
            num_remaining_points: u32,
            last_axis: u32,
            depth: u32,
        }

        let dimension = self.dimension as usize;
        let Some(row_len) = dimension.checked_mul(2) else {
            return false;
        };
        row.clear();
        if row.try_reserve(row_len).is_err() {
            return false;
        }
        row.resize(row_len, 0);
        undo.clear();
        let mut depth = 0u32;

        let mut stack: Vec<Status> = Vec::new();
        stack.push(Status {
            num_remaining_points: num_points,
            last_axis: 0,
            depth: 0,
        });

        while let Some(status) = stack.pop() {
            let num_remaining_points = status.num_remaining_points;
            let last_axis = status.last_axis;

            // The second half of the split just made is at the current depth,
            // and its row needs nothing undone. It is the node popped after
            // every split that has one.
            if status.depth != depth {
                // The ordering of the stack keeps every pending node at or
                // above the current depth. A node below it would be reading a
                // row this walk never built.
                if status.depth > depth {
                    return false;
                }
                while let Some(&split) = undo.last() {
                    if split.depth < status.depth {
                        break;
                    }
                    let axis = split.axis as usize;
                    row[axis] = split.old_base;
                    if split.depth == status.depth {
                        // The node's own split, whose level stays raised.
                        break;
                    }
                    row[dimension + axis] = split.old_level;
                    undo.pop();
                }
                depth = status.depth;
            }
            // Both halves of the row are `dimension` long. Saying so for the
            // levels too lets the leaf loop below check one bound for the
            // base, the levels and the output point together.
            let (base, levels) = row.split_at_mut(dimension);
            let Some(levels) = levels.get_mut(..dimension) else {
                return false;
            };

            if num_remaining_points > num_points {
                return false;
            }

            let Some(axis) = self.get_axis(num_remaining_points, levels, last_axis) else {
                return false;
            };
            if axis >= self.dimension {
                return false;
            }
            let axis = axis as usize;

            let level = levels[axis];

            if (self.bit_length - level) == 0 {
                let run_len = num_remaining_points as usize * self.dimension as usize;
                let total_len = self.num_points as usize * self.dimension as usize;
                if !reserve_constant_run(out, total_len, run_len) {
                    return false;
                }
                for _ in 0..num_remaining_points {
                    out.extend_from_slice(base);
                    self.num_decoded_points += 1;
                }
                continue;
            }

            if num_remaining_points <= 2 {
                for _ in 0..num_remaining_points {
                    let start = out.len();
                    out.resize(start + dimension, 0);
                    let p = &mut out[start..];
                    for axis_j in (axis..dimension).chain(0..axis) {
                        let num_bits = self.bit_length - levels[axis_j];
                        let mut value = 0u32;
                        if num_bits != 0
                            && !self
                                .remaining_bits_decoder
                                .decode_least_significant_bits32(num_bits, &mut value)
                        {
                            return false;
                        }
                        p[axis_j] = value | base[axis_j];
                    }
                    self.num_decoded_points += 1;
                }
                continue;
            }

            if self.num_decoded_points > self.num_points {
                return false;
            }

            let num_remaining_bits = self.bit_length - level;
            let modifier = 1u32 << (num_remaining_bits - 1);

            let incoming_bits = most_significant_bit(num_remaining_points);
            let mut number = 0u32;
            let dec_ok = if let NumbersDecoder::Folded(f) = &mut self.numbers_decoder {
                f.decode_least_significant_bits32(incoming_bits, &mut number)
            } else {
                self.decode_number(incoming_bits, &mut number)
            };
            if !dec_ok {
                return false;
            }

            let mut first_half = num_remaining_points / 2;
            if first_half < number {
                return false;
            }
            first_half -= number;
            let mut second_half = num_remaining_points - first_half;

            if first_half != second_half {
                // The loop count comes from the stream, so a tree can claim
                // more splits than the half bits cover. `DirectBitDecoder`
                // reports the exhaustion exactly, and the walk refuses rather
                // than invent the swap.
                let Some(keep_order) = self.half_decoder.decode_next_bit() else {
                    return false;
                };
                if !keep_order {
                    std::mem::swap(&mut first_half, &mut second_half);
                }
            }

            // Both halves see the split axis one level deeper. The first half
            // stays at this depth and keeps the base, the second goes one
            // deeper with the split bit set in its base.
            let Some(child_depth) = depth.checked_add(1) else {
                return false;
            };
            undo.push(SplitUndo {
                depth,
                axis: axis as u32,
                old_level: levels[axis],
                old_base: base[axis],
            });
            levels[axis] += 1;
            base[axis] += modifier;

            if first_half != 0 {
                stack.push(Status {
                    num_remaining_points: first_half,
                    last_axis: axis as u32,
                    depth,
                });
            }
            if second_half != 0 {
                stack.push(Status {
                    num_remaining_points: second_half,
                    last_axis: axis as u32,
                    depth: child_depth,
                });
            }
            depth = child_depth;
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_partition(
        data: &mut [u32],
        dim: usize,
        begin: usize,
        end: usize,
        axis: usize,
        value: u32,
    ) -> usize {
        let mut first = begin;
        let mut last = end;
        loop {
            loop {
                if first == last {
                    return first;
                }
                if data[first * dim + axis] >= value {
                    break;
                }
                first += 1;
            }
            loop {
                last -= 1;
                if first == last {
                    return first;
                }
                if data[last * dim + axis] < value {
                    break;
                }
            }
            let (head, tail) = data.split_at_mut(last * dim);
            head[first * dim..][..dim].swap_with_slice(&mut tail[..dim]);
            first += 1;
        }
    }

    #[test]
    fn partition_fixed_dims_match_generic_two_ended_scan() {
        let mut state = 0x517cc1b727220a95u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 32) as u32) % 16
        };

        for dim in [3usize, 4, 5, 6, 7, 8] {
            for len in [
                0usize, 1, 2, 3, 7, 11, 12, 13, 16, 24, 31, 32, 33, 47, 63, 64, 65, 127, 128, 129,
                191, 192, 257, 512,
            ] {
                let mut base = PointDVector::new(len, dim);
                for v in base.as_mut_slice() {
                    *v = next();
                }
                for axis in 0..dim {
                    for value in [0u32, 1, 8, 15, 16] {
                        for (begin, end) in [
                            (0, len),
                            (len / 4, len.saturating_sub(len / 5)),
                            (len / 2, len / 2),
                        ] {
                            if begin > end {
                                continue;
                            }
                            let mut actual = base.clone();
                            let mut expected = base.as_slice().to_vec();
                            let actual_split = actual.partition(begin, end, axis, value);
                            let expected_split =
                                reference_partition(&mut expected, dim, begin, end, axis, value);
                            assert_eq!(
                                actual_split, expected_split,
                                "split mismatch dim={dim} len={len} axis={axis} value={value} range={begin}..{end}"
                            );
                            assert_eq!(
                                actual.as_slice(),
                                expected.as_slice(),
                                "permutation mismatch dim={dim} len={len} axis={axis} value={value} range={begin}..{end}"
                            );
                        }
                    }
                }
            }
        }

        // Coordinates and split values at the top of the `u32` range: the
        // random grid above stays below 16, so a signed comparison would pass
        // it unnoticed. Alternating extremes cross the transition threshold
        // and take the block path.
        let extremes = [0u32, 1, 0x7fff_ffff, 0x8000_0000, u32::MAX - 1, u32::MAX];
        for dim in [3usize, 4, 5, 6, 7, 8] {
            for len in [12usize, 13, 24, 32, 33, 64, 128, 129, 257] {
                for pattern in 0..4 {
                    let mut base = PointDVector::new(len, dim);
                    for (i, v) in base.as_mut_slice().iter_mut().enumerate() {
                        let point = i / dim;
                        *v = match pattern {
                            0 => [0, u32::MAX][point % 2],
                            1 => [0x7fff_ffff, 0x8000_0000][point % 2],
                            2 => 0x8000_0000,
                            _ => {
                                if point < len / 2 {
                                    0
                                } else {
                                    u32::MAX
                                }
                            }
                        };
                    }
                    for axis in 0..dim {
                        for value in extremes {
                            let mut actual = base.clone();
                            let mut expected = base.as_slice().to_vec();
                            let actual_split = actual.partition(0, len, axis, value);
                            let expected_split =
                                reference_partition(&mut expected, dim, 0, len, axis, value);
                            assert_eq!(
                                actual_split, expected_split,
                                "split mismatch dim={dim} len={len} pattern={pattern} axis={axis} value={value:#x}"
                            );
                            assert_eq!(
                                actual.as_slice(),
                                expected.as_slice(),
                                "permutation mismatch dim={dim} len={len} pattern={pattern} axis={axis} value={value:#x}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn get_and_encode_axis_matches_reference_across_dimensions() {
        fn reference_best_axis(
            points: &PointDVector,
            begin: usize,
            end: usize,
            old_base: &[u32],
            levels: &[u32],
            bit_length: u32,
        ) -> u32 {
            let dim = points.dimension();
            let size = (end - begin) as u32;
            let mut best_axis = 0u32;
            let mut max_dev = 0u32;
            for i in 0..dim {
                let rem = bit_length - levels[i];
                if rem > 0 {
                    let split = old_base[i] + (1u32 << (rem - 1));
                    let cnt = (begin..end).filter(|&p| points.point(p)[i] < split).count() as u32;
                    let dev = cnt.max(size - cnt);
                    if dev > max_dev {
                        max_dev = dev;
                        best_axis = i as u32;
                    }
                }
            }
            best_axis
        }

        let mut state = 0xfeedfacecafebeefu64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 32) as u32) & 0xFF
        };

        for dim in [1usize, 2, 3, 4, 5, 6, 7, 8] {
            let mut pts = PointDVector::new(96, dim);
            for (idx, v) in pts.as_mut_slice().iter_mut().enumerate() {
                let comp = idx % dim;
                // Keep one high-bit-constant axis when dim >= 4 to exercise `first_const`.
                *v = if dim >= 4 && comp == 1 {
                    (next() & 0x7F) | 0x80
                } else {
                    next()
                };
            }
            let base = vec![0u32; dim];
            // Include a case where axis 0 is already exhausted (level == bit_length)
            // and a case where all axes are exhausted.
            let level_cases = [
                vec![0u32; dim],
                (0..dim)
                    .map(|i| if i == 0 { 8 } else { i as u32 % 4 })
                    .collect(),
                vec![8u32; dim],
            ];
            for levels in level_cases {
                // Exercise both `size >= 64` (8..88) and `size < 64` (8..40) ranges.
                for (begin, end) in [(8usize, 88usize), (8, 40)] {
                    let mut enc = DynamicIntegerPointsKdTreeEncoder::new(6, dim as u32);
                    enc.bit_length = 8;
                    enc.compute_axis_masks(&pts, 8);
                    enc.axis_encoder.start_encoding();
                    let got = enc.get_and_encode_axis(&pts, begin, end, &base, &levels, 0);
                    let want = if end - begin < 64 {
                        // Small-node cl=6 rule: first axis with minimal level.
                        let mut best = 0usize;
                        let mut min_level = levels[0];
                        for (a, &lvl) in levels.iter().enumerate().skip(1) {
                            if lvl < min_level {
                                min_level = lvl;
                                best = a;
                            }
                        }
                        best as u32
                    } else {
                        reference_best_axis(&pts, begin, end, &base, &levels, 8)
                    };
                    assert_eq!(
                        got, want,
                        "dim={dim} range={begin}..{end} levels={levels:?}"
                    );
                    let fixed = with_fixed_dim!(
                        dim,
                        |D| Some(enc.best_axis_fixed::<D>(&pts, begin, end, &base, &levels)),
                        _ => None,
                    );
                    assert_eq!(
                        fixed.is_some(),
                        (3..=if cfg!(target_arch = "wasm32") { 6 } else { 8 }).contains(&dim),
                        "fixed specialization presence mismatch for dim={dim}"
                    );
                    if end - begin >= 64 {
                        if let Some(fixed) = fixed {
                            assert_eq!(
                                fixed, want,
                                "fixed dim={dim} range={begin}..{end} levels={levels:?}"
                            );
                        }
                    }
                }
            }
        }

        // Exercise `first_const >= 2` with a locally-constant earlier axis and a
        // probe miss (a single differing point off the 8 sampled indices).
        for dim in [4usize, 6, 8] {
            let mut pts = PointDVector::new(96, dim);
            for (idx, v) in pts.as_mut_slice().iter_mut().enumerate() {
                let comp = idx % dim;
                let p = idx / dim;
                *v = if comp == 3 {
                    0x80 | (next() & 0x7F)
                } else if comp == 1 {
                    if !(8..72).contains(&p) {
                        0x80
                    } else {
                        0x10
                    }
                } else {
                    next()
                };
            }
            let base = vec![0u32; dim];
            let levels = vec![0u32; dim];

            // Subrange 8..72 has comp 1 locally constant (< 0x80), so best_axis is 1.
            let mut enc = DynamicIntegerPointsKdTreeEncoder::new(6, dim as u32);
            enc.bit_length = 8;
            enc.compute_axis_masks(&pts, 8);
            enc.axis_encoder.start_encoding();
            let got_local = enc.get_and_encode_axis(&pts, 8, 72, &base, &levels, 0);
            let want_local = reference_best_axis(&pts, 8, 72, &base, &levels, 8);
            assert_eq!(got_local, 1);
            assert_eq!(want_local, 1);
            if let Some(fixed) = with_fixed_dim!(
                dim,
                |D| Some(enc.best_axis_fixed::<D>(&pts, 8, 72, &base, &levels)),
                _ => None,
            ) {
                assert_eq!(fixed, want_local);
            }

            // Put a single differing point on comp 1 at p = 13 (missed by the 8-point probe).
            pts.as_mut_slice()[13 * dim + 1] = 0x80;
            let got_miss = enc.get_and_encode_axis(&pts, 8, 72, &base, &levels, 0);
            let want_miss = reference_best_axis(&pts, 8, 72, &base, &levels, 8);
            assert_eq!(got_miss, 3);
            assert_eq!(want_miss, 3);
            if let Some(fixed) = with_fixed_dim!(
                dim,
                |D| Some(enc.best_axis_fixed::<D>(&pts, 8, 72, &base, &levels)),
                _ => None,
            ) {
                assert_eq!(fixed, want_miss);
            }
        }
    }

    #[cfg(all(feature = "encoder", feature = "decoder"))]
    #[test]
    fn kd_tree_cl6_roundtrips_dim3_and_other_dimensions() {
        let mut state = 0x123456789abcdef0u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 32) as u32) & 0x3FF
        };

        for dim in [1usize, 2, 3, 4, 5, 6, 7, 8] {
            for (bits, constant_alpha) in [(0u32, false), (10, false), (32, true)] {
                let num_points = 128;
                let mut pts = PointDVector::new(num_points, dim);
                for (idx, v) in pts.as_mut_slice().iter_mut().enumerate() {
                    *v = match bits {
                        0 => 0,
                        32 if constant_alpha && (idx % dim) == dim - 1 => {
                            0xff00_0000 | (next() & 0x00ff_ffff)
                        }
                        32 => next() & 0x0fff,
                        _ => next(),
                    };
                }
                let mut expected: Vec<Vec<u32>> =
                    (0..num_points).map(|i| pts.point(i).to_vec()).collect();
                expected.sort();

                let mut enc = DynamicIntegerPointsKdTreeEncoder::new(6, dim as u32);
                let mut enc_buf = EncoderBuffer::new();
                enc.encode_points(&mut pts, bits, &mut enc_buf);

                let mut dec_buf = DecoderBuffer::new(enc_buf.data());
                let mut dec = DynamicIntegerPointsKdTreeDecoder::new(6, dim as u32);
                let out = dec
                    .decode_points(&mut dec_buf, num_points as u32)
                    .unwrap_or_else(|err| panic!("decode failed for dim={dim} bits={bits}: {err}"));
                let mut decoded: Vec<Vec<u32>> =
                    out.chunks_exact(dim).map(|c| c.to_vec()).collect();
                decoded.sort();
                assert_eq!(
                    decoded, expected,
                    "roundtrip mismatch for dim={dim} bits={bits}"
                );
            }
        }
    }

    #[cfg(all(feature = "encoder", feature = "decoder"))]
    #[test]
    fn constant_run_reserves_the_declared_output_exactly() {
        // Zero-valued points at bit length zero code to a single run that
        // reads nothing; the decoder must hold exactly the declared output,
        // not a doubled buffer grown into it.
        let num_points = 100_000;
        for dim in [1usize, 3, 4, 6] {
            let mut pts = PointDVector::new(num_points, dim);
            let mut enc = DynamicIntegerPointsKdTreeEncoder::new(6, dim as u32);
            let mut enc_buf = EncoderBuffer::new();
            enc.encode_points(&mut pts, 0, &mut enc_buf);

            let mut dec_buf = DecoderBuffer::new(enc_buf.data());
            let mut dec = DynamicIntegerPointsKdTreeDecoder::new(6, dim as u32);
            let out = dec
                .decode_points(&mut dec_buf, num_points as u32)
                .unwrap_or_else(|err| panic!("decode failed for dim={dim}: {err}"));
            assert_eq!(out.len(), num_points * dim, "dim={dim}");
            assert_eq!(out.capacity(), out.len(), "dim={dim}");
            assert!(out.iter().all(|&v| v == 0), "dim={dim}");
        }
    }

    #[cfg(feature = "decoder")]
    #[test]
    fn get_axis_rejects_truncated_axis_stream() {
        let mut decoder = DynamicIntegerPointsKdTreeDecoder::new(6, 3);
        let levels = [0, 0, 0];

        assert_eq!(decoder.get_axis(64, &levels, 0), None);
    }

    /// The fixed walks read a large `cl = 6` node's axis from the stream
    /// themselves, and four bits can name an axis past the last.
    #[cfg(feature = "decoder")]
    #[test]
    fn fixed_walk_rejects_an_axis_past_the_dimension() {
        // One word of ones: the first axis read is 15.
        let axis_stream = [4u8, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
        for dim in 3..=8 {
            let mut decoder = DynamicIntegerPointsKdTreeDecoder::new(6, dim);
            decoder.bit_length = 12;
            decoder.num_points = 64;
            assert!(decoder
                .axis_decoder
                .start_decoding(&mut DecoderBuffer::new(&axis_stream)));
            let mut out = Vec::new();
            assert!(!decoder.decode_internal(64, &mut out), "dim {dim}");
            assert!(out.is_empty(), "dim {dim}");
        }
    }

    #[cfg(all(feature = "encoder", feature = "decoder"))]
    #[test]
    fn kd_tree_handles_leaf_and_axis_scan_boundaries() {
        for cl in [2u8, 5, 6] {
            for dim in [3usize, 4, 5, 6, 7, 8] {
                for &num_points in &[1usize, 2, 3, 63, 64, 65] {
                    let mut state = (cl as u64) << 24 | (dim as u64) << 8 | (num_points as u64);
                    let mut next = || {
                        state = state
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        ((state >> 32) as u32) & 0x0FFF
                    };
                    let mut pts = PointDVector::new(num_points, dim);
                    for (idx, v) in pts.as_mut_slice().iter_mut().enumerate() {
                        *v = if idx % dim == dim - 1 {
                            0x0800 | (next() & 0x03FF)
                        } else {
                            next()
                        };
                    }
                    let mut expected: Vec<Vec<u32>> =
                        (0..num_points).map(|i| pts.point(i).to_vec()).collect();
                    expected.sort();

                    let mut enc = DynamicIntegerPointsKdTreeEncoder::new(cl, dim as u32);
                    let mut enc_buf = EncoderBuffer::new();
                    enc.encode_points(&mut pts, 12, &mut enc_buf);

                    let mut dec_buf = DecoderBuffer::new(enc_buf.data());
                    let mut dec = DynamicIntegerPointsKdTreeDecoder::new(cl, dim as u32);
                    let out = dec
                        .decode_points(&mut dec_buf, num_points as u32)
                        .expect("kd-tree boundary decode must succeed");
                    let mut decoded: Vec<Vec<u32>> =
                        out.chunks_exact(dim).map(|c| c.to_vec()).collect();
                    decoded.sort();
                    assert_eq!(
                        decoded, expected,
                        "mismatch for cl={cl} dim={dim} num_points={num_points}"
                    );
                }
            }
        }
    }

    #[cfg(feature = "encoder")]
    #[test]
    fn compute_axis_masks_disables_constant_bit_skip_when_coordinate_exceeds_bit_length() {
        let mut pts = PointDVector::new(4, 3);
        // Declared bit_length is 8, but point 2 has 0x100 on axis 0.
        pts.as_mut_slice()
            .copy_from_slice(&[1, 2, 3, 4, 5, 6, 0x100, 8, 9, 10, 11, 12]);
        let mut enc = DynamicIntegerPointsKdTreeEncoder::new(6, 3);
        enc.compute_axis_masks(&pts, 8);
        assert!(
            !enc.all_fit_in_bit_length,
            "coordinates outside [0, 1 << bit_length) must disable O(1) bitmask skip"
        );

        // Fitting values enable the fast path cleanly.
        pts.point_mut(2)[0] = 0xFF;
        enc.compute_axis_masks(&pts, 8);
        assert!(enc.all_fit_in_bit_length);
    }

    #[cfg(all(feature = "encoder", feature = "decoder"))]
    #[test]
    fn fixed_walks_match_generic_walks_byte_and_order_for_dim_3_to_8() {
        for cl in [2u8, 5, 6] {
            for dim in 3usize..=8 {
                // Exercise both small-root (`size < 64`) and large-root (`size >= 64`) trees.
                for num_points in [37usize, 71] {
                    // Mix distinct LCG points with an equal-point cluster and high-bit-constant axis.
                    let mut state = (cl as u64) << 24 | (dim as u64) << 8 | (num_points as u64);
                    let mut next = || {
                        state = state
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        ((state >> 32) as u32) & 0x0FFF
                    };
                    let mut pts_fixed = PointDVector::new(num_points, dim);
                    for p in 0..num_points {
                        let row = pts_fixed.point_mut(p);
                        if p >= num_points - 4 {
                            row.fill(0x0ABC_DEF0);
                        } else {
                            for (c, v) in row.iter_mut().enumerate() {
                                *v = if c == dim - 1 {
                                    0x8000_0000 | next()
                                } else {
                                    next()
                                };
                            }
                        }
                    }
                    let mut pts_generic = pts_fixed.clone();

                    // Encode with `encode_points` (dispatches to `encode_walk_fixed` for dim 3..=8).
                    let mut fixed_buf = EncoderBuffer::new();
                    DynamicIntegerPointsKdTreeEncoder::new(cl, dim as u32).encode_points(
                        &mut pts_fixed,
                        32,
                        &mut fixed_buf,
                    );

                    // Encode the exact same points directly via generic `encode_walk`.
                    let mut generic_enc = DynamicIntegerPointsKdTreeEncoder::new(cl, dim as u32);
                    let mut generic_buf = EncoderBuffer::new();
                    generic_enc.bit_length = 32;
                    generic_buf.encode_u32(32);
                    generic_buf.encode_u32(num_points as u32);
                    generic_enc.compute_axis_masks(&pts_generic, 32);
                    generic_enc.numbers_encoder.start_encoding();
                    generic_enc.remaining_bits_encoder.start_encoding();
                    generic_enc.axis_encoder.start_encoding();
                    generic_enc.half_encoder.start_encoding();
                    let (mut row, mut undo) = (Vec::new(), Vec::new());
                    generic_enc.encode_walk(&mut pts_generic, &mut row, &mut undo);
                    generic_enc.numbers_encoder.end_encoding(&mut generic_buf);
                    generic_enc
                        .remaining_bits_encoder
                        .end_encoding(&mut generic_buf);
                    generic_enc.axis_encoder.end_encoding(&mut generic_buf);
                    generic_enc.half_encoder.end_encoding(&mut generic_buf);

                    assert_eq!(
                        fixed_buf.data(),
                        generic_buf.data(),
                        "encoded byte mismatch for cl={cl} dim={dim}"
                    );

                    // Compare decoded point vectors in exact traversal order (`decode_walk_fixed` vs `decode_walk`).
                    let mut dec_fixed = DynamicIntegerPointsKdTreeDecoder::new(cl, dim as u32);
                    let mut db_fixed = DecoderBuffer::new(fixed_buf.data());
                    let out_fixed = dec_fixed
                        .decode_points(&mut db_fixed, num_points as u32)
                        .unwrap();

                    let mut dec_gen = DynamicIntegerPointsKdTreeDecoder::new(cl, dim as u32);
                    let mut db_gen = DecoderBuffer::new(fixed_buf.data());
                    dec_gen.bit_length = db_gen.decode_u32().unwrap();
                    dec_gen.num_points = db_gen.decode_u32().unwrap();
                    assert!(dec_gen.numbers_decoder.start_decoding(&mut db_gen));
                    assert!(dec_gen.remaining_bits_decoder.start_decoding(&mut db_gen));
                    assert!(dec_gen.axis_decoder.start_decoding(&mut db_gen));
                    assert!(dec_gen.half_decoder.start_decoding(&mut db_gen));
                    let mut out_gen = Vec::with_capacity(num_points * dim);
                    let (mut d_row, mut d_undo) = (Vec::new(), Vec::new());
                    assert!(dec_gen.decode_walk(
                        num_points as u32,
                        &mut out_gen,
                        &mut d_row,
                        &mut d_undo
                    ));
                    assert_eq!(
                        out_fixed, out_gen,
                        "decoded traversal order mismatch for cl={cl} dim={dim} n={num_points}"
                    );
                }
            }
        }
    }

    #[cfg(all(feature = "encoder", feature = "decoder"))]
    #[test]
    fn decode_error_counts_points_of_a_partial_leaf() {
        let mut buf = EncoderBuffer::new();
        // Header: bit_length = 8, num_points = 2 (dim = 3 -> 24 bits/point <= 32).
        buf.encode_u32(8);
        buf.encode_u32(2);
        // numbers, remaining_bits, axis, half DirectBitDecoder streams (cl = 0):
        // each starts with byte length (multiple of 4) followed by u32 words.
        for stream_words in [
            &[0u32][..],           // numbers (unused for 2-point leaf)
            &[0x1234_5600u32][..], // remaining_bits: 32b fits point 1 (24b), truncates point 2 (needs 48b)
            &[0u32][..],           // axis (unused for cl = 0)
            &[0u32][..],           // half (unused for 2-point leaf)
        ] {
            buf.encode_u32((stream_words.len() * 4) as u32);
            buf.encode_u32_slice(stream_words);
        }

        let mut decoder = DynamicIntegerPointsKdTreeDecoder::new(0, 3);
        let mut db = DecoderBuffer::new(buf.data());
        let err = decoder.decode_points(&mut db, 2).unwrap_err();
        assert!(
            err.to_string()
                .contains("KD-tree traversal failed after 1 of 2 points"),
            "unexpected error: {err}"
        );
    }
}
