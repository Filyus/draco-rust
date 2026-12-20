//! Partition routines for points with a compile-time dimension.
//!
//! Every path must produce the exact permutation of the scalar two-ended scan.
//! Leaves with one or two points write their remaining bits in that order, so
//! a different permutation can change the encoded bytes at the same split index.

/// [`super::PointDVector::partition`] for a dimension known at compile time.
///
/// Keeping `axis` as a runtime index rather than specializing `<DIM, AXIS>`
/// avoids generating up to 8 copies of the partition loop per dimension; on
/// 200k-point clouds that saves I-cache and makes encoding 3-6% faster while
/// shrinking the WebAssembly encoder module.
#[inline(always)]
pub(super) fn partition_fixed<const DIM: usize>(
    pts: &mut [[u32; DIM]],
    axis: usize,
    value: u32,
) -> usize {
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
