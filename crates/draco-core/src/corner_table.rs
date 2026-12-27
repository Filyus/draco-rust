//! Corner-table mesh connectivity.
//!
//! [`CornerTable`] is Draco's corner-based connectivity structure: each triangle
//! contributes three corners, and `next`/`previous`/`opposite` plus the
//! corner→vertex map let traversal walk the mesh in O(1) per step. It underpins
//! EdgeBreaker connectivity and every mesh prediction scheme. Port of Draco's
//! `corner_table.h`.

use crate::geometry_indices::{
    CornerIndex, FaceIndex, VertexIndex, INVALID_CORNER_INDEX, INVALID_VERTEX_INDEX,
};

/// Exact counts of the corner table's array loads, per accessor, for comparing
/// this port against the C++ it was ported from.
///
/// Loads rather than calls, because the two sides do not agree on what a call
/// is: this port fuses `Opposite(Next(c))` into one bounds-checked lookup
/// where C++ makes three calls, so a per-method comparison of `next` or
/// `opposite` would report a difference the fusion created rather than work
/// either side does or skips. Every accessor here performs exactly one load,
/// and a load is the same event on both sides -- the metric round three of the
/// decode campaign used to put the two within 156 of each other.
///
/// Only loads made through the accessors are counted, on both sides; the
/// table's own build also indexes these arrays directly and is excluded.
///
/// Behind the off-by-default `count_table_loads` feature: the counters sit in
/// the hottest accessors in the crate, so a build carrying them is for counts
/// and never for timing.
#[cfg(feature = "count_table_loads")]
pub mod table_loads {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    /// Which array an accessor reads.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Array {
        Opposite,
        CornerToVertex,
        VertexCorners,
    }

    macro_rules! accessors {
        ($($variant:ident => ($name:literal, $array:ident),)+) => {
            /// One counted accessor.
            #[derive(Clone, Copy)]
            pub enum Accessor { $($variant,)+ }

            impl Accessor {
                pub const ALL: &'static [Accessor] = &[$(Accessor::$variant,)+];

                pub fn name(self) -> &'static str {
                    match self { $(Accessor::$variant => $name,)+ }
                }

                pub fn array(self) -> Array {
                    match self { $(Accessor::$variant => Array::$array,)+ }
                }
            }

            pub static COUNTS: [AtomicU64; Accessor::ALL.len()] =
                [$({ let _ = stringify!($variant); AtomicU64::new(0) },)+];
        };
    }

    accessors! {
        Opposite => ("opposite", Opposite),
        OppositeInternal => ("opposite (table build)", Opposite),
        LeftCorner => ("left_corner", Opposite),
        RightCorner => ("right_corner", Opposite),
        SwingLeft => ("swing_left", Opposite),
        SwingRight => ("swing_right", Opposite),
        Vertex => ("vertex", CornerToVertex),
        VertexAfter => ("vertex_after", CornerToVertex),
        VertexBefore => ("vertex_before", CornerToVertex),
        LeftMostCorner => ("left_most_corner", VertexCorners),
    }

    pub fn reset() {
        for counter in COUNTS.iter() {
            counter.store(0, Relaxed);
        }
    }

    pub fn count(accessor: Accessor) -> u64 {
        COUNTS[accessor as usize].load(Relaxed)
    }

    /// Loads of one array, summed over the accessors that read it.
    pub fn array_total(array: Array) -> u64 {
        Accessor::ALL
            .iter()
            .filter(|a| a.array() == array)
            .map(|a| count(*a))
            .sum()
    }
}

macro_rules! count_load {
    ($which:ident) => {
        #[cfg(feature = "count_table_loads")]
        {
            table_loads::COUNTS[table_loads::Accessor::$which as usize]
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    };
}

/// The stages [`CornerTable::init_with_stage_timings`] reports, in the order
/// it reports them.
#[derive(Clone, Copy, Debug)]
pub enum InitStage {
    OppositeCorners = 0,
    BreakNonManifoldEdges = 1,
    VertexCorners = 2,
}

impl InitStage {
    pub const COUNT: usize = 3;
    pub const ALL: [InitStage; Self::COUNT] = [
        InitStage::OppositeCorners,
        InitStage::BreakNonManifoldEdges,
        InitStage::VertexCorners,
    ];

    pub fn name(self) -> &'static str {
        match self {
            InitStage::OppositeCorners => "opposite_corners",
            InitStage::BreakNonManifoldEdges => "break_non_manifold",
            InitStage::VertexCorners => "vertex_corners",
        }
    }
}

/// One sink-vertex key's edges within a single pivot walk of
/// [`CornerTable::break_non_manifold_edges`]: the first two corners recorded
/// for it, and the walk they belong to. `corners[1] == INVALID_CORNER_INDEX`
/// marks a single-entry slot, keeping the struct at 12 bytes (half of a
/// `u64`-stamped struct with a separate `len` byte).
#[derive(Clone, Copy)]
struct SinkSlot {
    stamp: u32,
    corners: [CornerIndex; 2],
}

impl Default for SinkSlot {
    fn default() -> Self {
        Self {
            stamp: 0,
            corners: [INVALID_CORNER_INDEX; 2],
        }
    }
}

/// Next local corner index (`(local + 1) % 3`) within a triangle face.
pub(crate) const NEXT_LOCAL: [usize; 3] = [1, 2, 0];
/// Previous local corner index (`(local + 2) % 3`) within a triangle face.
pub(crate) const PREV_LOCAL: [usize; 3] = [2, 0, 1];

/// Whether [`CornerTable::break_non_manifold_edges`] populated
/// `vertex_corners` directly or fell back to `compute_vertex_corners`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VertexCornersStatus {
    Populated,
    NeedsRebuild,
    Invalid,
}

/// Whether any value is neither the `INVALID` sentinel nor below `bound`.
///
/// "sentinel, or below the bound" is one comparison, not two: adding one
/// wraps the sentinel (u32::MAX) to 0, which is below every bound, and
/// shifts every real value so that `>` catches exactly those at or past
/// the bound. It walks the maps of a 200k-corner table on the way
/// into each attribute traversal, so it wants to vectorise.
///
/// It did not, for eleven months, and the reason is the operator
/// rather than the loop. The reduction used to be a running `max`;
/// unsigned 32-bit max is `pmaxud`, which arrives with SSE4.1, and the
/// baseline `x86-64` target has SSE2, so the whole reduction stayed
/// scalar at 3.1 instructions per element -- 338,594 for the two
/// passes over an 18k-face grid, 2.1% of a decode.
///
/// The max was never wanted, though: the answer is a boolean, and an
/// OR of comparisons reduces just as well and *does* have an SSE2
/// form. Unsigned compare is reached through signed `pcmpgtd` by
/// biasing both sides by 2^31, and the bias costs nothing here because
/// it folds into the increment already being applied -- toggling the
/// top bit is adding 2^31 modulo 2^32, so `(v + 1) ^ 2^31` is
/// `v + 0x8000_0001` in the same instruction. Measured at baseline:
/// 216,785, a 36% cut, which is what rebuilding the *max* version for
/// `x86-64-v2` had bought (210,103) -- so the ISA gap is closed
/// without asking anything of whoever builds this crate.
///
/// Two earlier rewrites aimed at the loop's *shape* -- eight
/// accumulators to break the reduction's dependency chain, then
/// constant indices to hold them in registers -- each measured within
/// 30 instructions of the original, and the note recording that
/// concluded no loop change could help. That generalisation was
/// wrong: it was entitled only to "these two shapes do not help",
/// and the operator was never on trial. The boundary test of
/// `is_index_consistent` is what makes the bias safe to keep.
pub(crate) fn any_index_exceeds(values: impl Iterator<Item = u32>, bound: usize) -> bool {
    // A bound past u32 cannot be exceeded by a u32 value. Answered here rather
    // than by saturating the bound: the compiler takes a saturated bound apart
    // again and masks every comparison with "the bound fits", which on aarch64
    // more than doubles the loop.
    let Ok(bound) = u32::try_from(bound) else {
        return false;
    };
    let biased_bound = (bound ^ 0x8000_0000) as i32;
    values.fold(0u32, |hit, v| hit | index_exceeds(v, biased_bound)) != 0
}

/// `1` when `value` is neither the `INVALID` sentinel nor below the bound that
/// `biased_bound` is with its top bit toggled, `0` otherwise: one element of
/// [`any_index_exceeds`].
#[inline]
fn index_exceeds(value: u32, biased_bound: i32) -> u32 {
    (value.wrapping_add(0x8000_0001) as i32 > biased_bound) as u32
}

#[derive(Debug, Default, Clone)]
pub struct CornerTable {
    pub corner_to_vertex_map: Vec<VertexIndex>,
    pub opposite_corners: Vec<CornerIndex>,
    pub vertex_corners: Vec<CornerIndex>,
    #[allow(dead_code)]
    pub num_original_vertices: usize,
    pub num_degenerated_faces: usize,
    pub num_isolated_vertices: usize,
}

/// The next corner within the same face, sentinel test omitted.
///
/// Total on all of `u32` -- the arithmetic wraps rather than overflowing, so
/// there is no precondition on the caller and no way to reach a panic. What the
/// caller does owe is a reading of where the sentinel comes out, and that is
/// where this differs from [`prev_in_face`]:
///
/// This one **absorbs** the sentinel. `u32::MAX + 1` wraps to `0`, which is a
/// multiple of three, so the other arm answers `u32::MAX - 2` -- past the end of
/// any table this crate can build (a corner map that long would be sixteen
/// gigabytes), so the `get` it feeds answers `None` and the sentinel reappears.
/// That holds only while the result goes straight into a bounds-checked index:
/// **use it in the inner position only.** Returned to a caller it would be
/// `u32::MAX - 2`, which is not equal to [`INVALID_CORNER_INDEX`], and every fan
/// loop in this crate tests for the sentinel by equality.
#[inline(always)]
fn next_in_face(corner: u32) -> u32 {
    if !corner.wrapping_add(1).is_multiple_of(3) {
        corner.wrapping_add(1)
    } else {
        corner.wrapping_sub(2)
    }
}

/// The previous corner within the same face, sentinel test omitted.
///
/// Mirror of [`next_in_face`], and total for the same reason -- but this one
/// **preserves** the sentinel, which makes it safe in the outer position too.
/// `u32::MAX` is a multiple of three (its digits sum to 57), so the `+ 2` arm is
/// the one taken, and the saturation holds the answer at `u32::MAX`: the
/// sentinel in, the sentinel out, exactly as [`CornerTable::previous`] answers.
///
/// The saturation is the whole of it. Wrapping would answer `1` -- a perfectly
/// ordinary corner of the first face -- and a fan walk handed that instead of a
/// termination would keep going through unrelated geometry.
#[inline(always)]
fn prev_in_face(corner: u32) -> u32 {
    if !corner.is_multiple_of(3) {
        corner - 1
    } else {
        corner.saturating_add(2)
    }
}

impl CornerTable {
    pub fn new(num_faces: usize) -> Self {
        Self {
            corner_to_vertex_map: vec![INVALID_VERTEX_INDEX; num_faces * 3],
            opposite_corners: vec![INVALID_CORNER_INDEX; num_faces * 3],
            vertex_corners: Vec::new(),
            num_original_vertices: 0,
            num_degenerated_faces: 0,
            num_isolated_vertices: 0,
        }
    }

    /// Fallible constructor that reserves the corner storage through
    /// `try_reserve` so a bitstream-controlled `num_faces` cannot abort the
    /// process on a failed allocation; oversized counts return a `DracoError`
    /// instead. Behaviorally identical to [`CornerTable::new`] on success.
    pub fn try_new(num_faces: usize) -> Result<Self, crate::status::DracoError> {
        let num_corners = num_faces.checked_mul(3).ok_or_else(|| {
            crate::status::DracoError::general("Corner table size overflow".to_string())
        })?;

        let mut corner_to_vertex_map = Vec::new();
        corner_to_vertex_map
            .try_reserve_exact(num_corners)
            .map_err(|_| {
                crate::status::DracoError::general("Failed to allocate corner table".to_string())
            })?;
        corner_to_vertex_map.resize(num_corners, INVALID_VERTEX_INDEX);

        let mut opposite_corners = Vec::new();
        opposite_corners
            .try_reserve_exact(num_corners)
            .map_err(|_| {
                crate::status::DracoError::general("Failed to allocate corner table".to_string())
            })?;
        opposite_corners.resize(num_corners, INVALID_CORNER_INDEX);

        Ok(Self {
            corner_to_vertex_map,
            opposite_corners,
            vertex_corners: Vec::new(),
            num_original_vertices: 0,
            num_degenerated_faces: 0,
            num_isolated_vertices: 0,
        })
    }

    /// Grows the corner storage so `face` and its three corners are
    /// addressable, leaving `num_faces()` equal to the number of faces that
    /// have actually been created.
    ///
    /// Edgebreaker decoding creates faces strictly in order and only ever
    /// writes corners of the face it just created or of faces already built,
    /// so growing one face at a time is always sufficient. Sizing the table
    /// from the face count the bitstream *claims* instead lets a few hundred
    /// bytes of malformed input ask for gigabytes before any of the checks
    /// that would reject it have run.
    /// Reserves corner storage for `faces` without changing `num_faces()`.
    ///
    /// Growing a face at a time keeps a claimed face count from allocating
    /// anything, but it also reallocates: a large mesh moves through a chain of
    /// reallocations that together copy more than the final table holds.
    /// Reserving up front
    /// costs one allocation instead, so this takes a ceiling the caller has
    /// already bounded against the input rather than the count the header
    /// claims. Capacity only: a caller that over-reserves still sees the same
    /// `num_faces()` as it grows.
    pub fn try_reserve_faces(&mut self, faces: usize) -> Result<(), crate::status::DracoError> {
        let Some(num_corners) = faces.checked_mul(3) else {
            return Ok(());
        };
        for (vec_len, reserve) in [
            (self.corner_to_vertex_map.len(), true),
            (self.opposite_corners.len(), false),
        ] {
            let extra = num_corners.saturating_sub(vec_len);
            if extra == 0 {
                continue;
            }
            let result = if reserve {
                self.corner_to_vertex_map.try_reserve(extra)
            } else {
                self.opposite_corners.try_reserve(extra)
            };
            result.map_err(|_| {
                crate::status::DracoError::general("Failed to allocate corner table".to_string())
            })?;
        }
        Ok(())
    }

    /// Reserves `vertex_corners` for `vertices`, the same way
    /// [`try_reserve_faces`](Self::try_reserve_faces) reserves the other two
    /// tables -- and for the same reason: [`set_left_most_corner`](Self::set_left_most_corner)
    /// grows this one vertex at a time, from five different symbol arms
    /// during EdgeBreaker connectivity decode, and a claimed vertex count
    /// left unreserved reallocates every time the table crosses a new power
    /// of two.
    ///
    /// `vertices` must already be bounded against the input the same way
    /// [`try_reserve_faces`](Self::try_reserve_faces)'s `faces` is -- this
    /// takes no header count on faith.
    pub fn try_reserve_vertices(
        &mut self,
        vertices: usize,
    ) -> Result<(), crate::status::DracoError> {
        let extra = vertices.saturating_sub(self.vertex_corners.len());
        if extra == 0 {
            return Ok(());
        }
        self.vertex_corners.try_reserve(extra).map_err(|_| {
            crate::status::DracoError::general("Failed to allocate corner table".to_string())
        })
    }

    /// `declared_faces` is the face count the bitstream claims. It is only a
    /// growth target, never an allocation: when growth past the current
    /// capacity is needed, the new capacity is the smaller of doubling and the
    /// declared total (but never less than what this face needs). A truthful
    /// header therefore lands the table exactly at its final size instead of
    /// overshooting by up to 2x, while a header that lies large cannot reserve
    /// more than doubling already would, and one that lies small degrades to
    /// plain doubling once the table passes it -- amortized growth either way.
    pub fn try_grow_to_face(
        &mut self,
        face: usize,
        declared_faces: usize,
    ) -> Result<(), crate::status::DracoError> {
        let num_corners = face
            .checked_add(1)
            .and_then(|faces| faces.checked_mul(3))
            .ok_or_else(|| {
                crate::status::DracoError::general("Corner table size overflow".to_string())
            })?;
        if num_corners <= self.corner_to_vertex_map.len() {
            return Ok(());
        }
        self.try_grow_to_corners(num_corners, declared_faces)
    }

    /// Appends one face, for a caller that builds them strictly in order.
    ///
    /// The step the EdgeBreaker symbol loop takes is always the same one --
    /// one face on the end, with the capacity for it reserved before the loop
    /// -- and [`try_grow_to_face`](Self::try_grow_to_face) rederives that step
    /// every time: a checked multiply from the face index, a comparison
    /// against the current length, and another against that length plus three.
    /// Those are `13` instructions a face on top of the `24` bytes actually
    /// being written. Here the step is the signature, so what remains is the
    /// part that cannot be assumed -- that the two tables are in step, and
    /// that both have room -- and the general path below still handles a
    /// caller whose step is anything else.
    pub fn try_push_face(
        &mut self,
        declared_faces: usize,
    ) -> Result<(), crate::status::DracoError> {
        let len = self.corner_to_vertex_map.len();
        if self.opposite_corners.len() == len
            && self.corner_to_vertex_map.capacity() - len >= 3
            && self.opposite_corners.capacity() - len >= 3
        {
            self.corner_to_vertex_map
                .extend_from_slice(&[INVALID_VERTEX_INDEX; 3]);
            self.opposite_corners
                .extend_from_slice(&[INVALID_CORNER_INDEX; 3]);
            return Ok(());
        }
        let num_corners = len.checked_add(3).ok_or_else(|| {
            crate::status::DracoError::general("Corner table size overflow".to_string())
        })?;
        self.try_grow_to_corners(num_corners, declared_faces)
    }

    /// The growth policy both entry points share: reserve by doubling capped
    /// at the declared total, then fill the new corners.
    fn try_grow_to_corners(
        &mut self,
        num_corners: usize,
        declared_faces: usize,
    ) -> Result<(), crate::status::DracoError> {
        let declared_corners = declared_faces.saturating_mul(3);

        fn grow<T: Clone>(
            vec: &mut Vec<T>,
            num_corners: usize,
            declared_corners: usize,
            fill: T,
        ) -> Result<(), crate::status::DracoError> {
            if num_corners > vec.capacity() {
                let doubled = vec.capacity().saturating_mul(2).max(num_corners);
                let target = if vec.capacity() < declared_corners {
                    doubled.min(declared_corners).max(num_corners)
                } else {
                    doubled
                };
                vec.try_reserve_exact(target - vec.len()).map_err(|_| {
                    crate::status::DracoError::general(
                        "Failed to allocate corner table".to_string(),
                    )
                })?;
            }
            vec.resize(num_corners, fill);
            Ok(())
        }

        grow(
            &mut self.corner_to_vertex_map,
            num_corners,
            declared_corners,
            INVALID_VERTEX_INDEX,
        )?;
        grow(
            &mut self.opposite_corners,
            num_corners,
            declared_corners,
            INVALID_CORNER_INDEX,
        )
    }

    pub fn map_corner_to_vertex(&mut self, corner: CornerIndex, vertex: VertexIndex) {
        self.corner_to_vertex_map[corner.0 as usize] = vertex;
    }

    pub fn set_face_vertices(
        &mut self,
        face: FaceIndex,
        v0: crate::geometry_indices::PointIndex,
        v1: crate::geometry_indices::PointIndex,
        v2: crate::geometry_indices::PointIndex,
    ) {
        let c0 = self.first_corner(face);
        let c1 = self.next(c0);
        let c2 = self.previous(c0);

        self.map_corner_to_vertex(c0, VertexIndex(v0.0));
        self.map_corner_to_vertex(c1, VertexIndex(v1.0));
        self.map_corner_to_vertex(c2, VertexIndex(v2.0));

        // Ensure vertex_corners is large enough and set deterministically
        let max_v = usize::max(v0.0 as usize, usize::max(v1.0 as usize, v2.0 as usize));
        if self.vertex_corners.len() <= max_v {
            self.vertex_corners.resize(max_v + 1, INVALID_CORNER_INDEX);
        }
        self.vertex_corners[v0.0 as usize] = c0;
        self.vertex_corners[v1.0 as usize] = c1;
        self.vertex_corners[v2.0 as usize] = c2;
    }

    pub fn set_opposite(&mut self, corner: CornerIndex, opposite: CornerIndex) {
        self.opposite_corners[corner.0 as usize] = opposite;
    }

    /// Writes `opposite` at `corner`, answering whether the corner was on the
    /// table rather than panicking.
    ///
    /// A caller that has already compared the corner against `num_corners()`
    /// still pays the indexing's own panic check on top, because that count
    /// is the *other* map's length -- equal by invariant, but nothing the
    /// compiler can see. Bounding the write on the map it actually indexes
    /// collapses the pair into one check, on the connectivity decoder's
    /// three-calls-a-face path.
    #[inline]
    pub fn try_set_opposite(&mut self, corner: CornerIndex, opposite: CornerIndex) -> bool {
        match self.opposite_corners.get_mut(corner.0 as usize) {
            Some(slot) => {
                *slot = opposite;
                true
            }
            None => false,
        }
    }

    pub fn init(&mut self, faces: &[[VertexIndex; 3]]) -> bool {
        self.init_inner(faces, None)
    }

    /// [`CornerTable::init`], with each stage's wall time written to `stages`
    /// in the order [`InitStage`] gives.
    ///
    /// Profiling tooling only, and deliberately the same body as `init` rather
    /// than a copy of it: a split that drifts from the path it claims to
    /// describe is worse than no split, and this stage division has already
    /// overturned one hypothesis about where the table's time goes.
    pub fn init_with_stage_timings(
        &mut self,
        faces: &[[VertexIndex; 3]],
        stages: &mut [f64; InitStage::COUNT],
    ) -> bool {
        self.init_inner(faces, Some(stages))
    }

    fn init_inner(
        &mut self,
        faces: &[[VertexIndex; 3]],
        mut stages: Option<&mut [f64; InitStage::COUNT]>,
    ) -> bool {
        // Corner `3f + i` is face `f`'s vertex `i`, which is exactly the face
        // array read as one flat run -- so the map is that run, copied once,
        // rather than a bounds-checked store per corner over a fill that every
        // one of those stores would overwrite.
        self.corner_to_vertex_map.clear();
        self.corner_to_vertex_map
            .extend_from_slice(faces.as_flattened());

        // Every clock read sits behind `stages`, which is `None` on every path
        // but the profiler's. Not for the cost -- `init` runs once per encode
        // -- but because `Instant::now()` panics on `wasm32-unknown-unknown`,
        // where the standard library has no clock at all. An unguarded read
        // here aborts a web encode before it starts.
        let mut started = stages.as_ref().map(|_| std::time::Instant::now());
        let mut mark = |stages: &mut Option<&mut [f64; InitStage::COUNT]>, stage: InitStage| {
            if let Some(stages) = stages.as_deref_mut() {
                let now = std::time::Instant::now();
                if let Some(previous) = started {
                    stages[stage as usize] = now.duration_since(previous).as_secs_f64() * 1e6;
                }
                started = Some(now);
            }
        };

        let mut num_vertices = 0;
        if !self.compute_opposite_corners(&mut num_vertices) {
            return false;
        }
        mark(&mut stages, InitStage::OppositeCorners);

        let vertex_corners_status = self.break_non_manifold_edges(num_vertices);
        if vertex_corners_status == VertexCornersStatus::Invalid {
            return false;
        }
        mark(&mut stages, InitStage::BreakNonManifoldEdges);

        if vertex_corners_status == VertexCornersStatus::NeedsRebuild
            && !self.compute_vertex_corners(num_vertices)
        {
            return false;
        }
        mark(&mut stages, InitStage::VertexCorners);

        // num_degenerated_faces is counted inside compute_opposite_corners,
        // against the pre-split vertex map, matching where C++ counts it.

        self.num_isolated_vertices = 0;
        for v in 0..self.num_vertices() {
            if self.vertex_corners[v] == INVALID_CORNER_INDEX {
                self.num_isolated_vertices += 1;
            }
        }

        // In debug builds perform an invariant check to catch subtle topology bugs early.
        debug_assert!(self.validate_invariants());

        true
    }

    pub fn num_vertices(&self) -> usize {
        self.vertex_corners.len()
    }

    pub fn num_isolated_vertices(&self) -> usize {
        self.num_isolated_vertices
    }

    pub fn num_degenerated_faces(&self) -> usize {
        self.num_degenerated_faces
    }

    /// Whether a face has two corners on the same vertex.
    ///
    /// A face's three corners are three consecutive entries of the map, so the
    /// triple is one chunk: one bound to prove where the three accessors proved
    /// three, and none of the in-face arithmetic they each carry. Both answers
    /// a caller can get out of a face past the end are the same one the
    /// composition gave -- an out-of-range chunk here, three invalid vertices
    /// there -- and the invalid face lands past the end by being `u32::MAX`.
    pub fn is_degenerated(&self, face: FaceIndex) -> bool {
        let Some(&[v0, v1, v2]) = self
            .corner_to_vertex_map
            .as_chunks::<3>()
            .0
            .get(face.0 as usize)
        else {
            return true;
        };
        v0 == v1 || v0 == v2 || v1 == v2
    }

    pub fn num_corners(&self) -> usize {
        self.corner_to_vertex_map.len()
    }

    /// A fan can visit each corner at most once, even across two sweeps
    /// from an interior starting point. Count visits before indexing, including
    /// corners that contribute no prediction.
    #[inline]
    pub(crate) fn visit_fan_corner(
        &self,
        corner: CornerIndex,
        visits: &mut usize,
    ) -> crate::status::Status {
        #[cold]
        #[inline(never)]
        fn invalid_fan() -> crate::status::DracoError {
            crate::status::DracoError::general("Invalid corner or cycle in vertex fan".to_string())
        }
        if corner.0 as usize >= self.num_corners() || *visits >= self.num_corners() {
            return Err(invalid_fan());
        }
        *visits += 1;
        Ok(())
    }

    /// Validate that the corner maps are internally consistent so a traversal can
    /// index per-vertex / per-face arrays sized from the table counts without
    /// risking an out-of-bounds panic. Every vertex index must be `INVALID` or
    /// `< num_vertices`, every opposite-corner index must be `INVALID` or
    /// `< num_corners`, and the opposite map must match the corner count.
    /// Malformed (e.g. attribute-seam-modified) tables can violate these and
    /// would otherwise panic on direct indexing in debug and release builds.
    /// O(num_corners); intended for once-per-traversal use off the hot path.
    pub fn is_index_consistent(&self) -> bool {
        self.opposites_are_consistent()
            && !any_index_exceeds(
                self.corner_to_vertex_map.iter().map(|v| v.0),
                self.vertex_corners.len(),
            )
    }

    /// The opposite-corner half of [`is_index_consistent`](Self::is_index_consistent):
    /// the map matches the corner count and every entry is `INVALID` or below
    /// it. A caller that already streams the corner-to-vertex map can check
    /// that half in the same pass with [`any_index_exceeds`] and call only
    /// this one, so the map is read once instead of twice.
    pub(crate) fn opposites_are_consistent(&self) -> bool {
        self.opposite_corners.len() == self.corner_to_vertex_map.len()
            && !any_index_exceeds(
                self.opposite_corners.iter().map(|c| c.0),
                self.corner_to_vertex_map.len(),
            )
    }

    pub fn num_faces(&self) -> usize {
        self.corner_to_vertex_map.len() / 3
    }

    pub fn add_new_vertex(&mut self) -> VertexIndex {
        let new_idx = self.vertex_corners.len();
        self.vertex_corners.push(INVALID_CORNER_INDEX);
        VertexIndex(new_idx as u32)
    }

    pub fn left_most_corner(&self, v: VertexIndex) -> CornerIndex {
        count_load!(LeftMostCorner);
        if v.0 < self.vertex_corners.len() as u32 {
            self.vertex_corners[v.0 as usize]
        } else {
            INVALID_CORNER_INDEX
        }
    }

    pub fn set_left_most_corner(&mut self, v: VertexIndex, c: CornerIndex) {
        let idx = v.0 as usize;
        if idx >= self.vertex_corners.len() {
            self.vertex_corners.resize(idx + 1, INVALID_CORNER_INDEX);
        }
        self.vertex_corners[idx] = c;
    }

    pub fn make_vertex_isolated(&mut self, v: VertexIndex) {
        if v.0 < self.vertex_corners.len() as u32 {
            self.vertex_corners[v.0 as usize] = INVALID_CORNER_INDEX;
        }
    }

    /// The corner across the edge from `corner`, or the invalid sentinel.
    ///
    /// Total, like [`vertex`](Self::vertex): the sentinel already meant "no
    /// such corner", and a corner past the table now returns it too rather
    /// than panicking. Roughly twenty-five index expressions across this file
    /// funnel through these two, and the corners reaching them come from
    /// decoded connectivity -- `is_index_consistent` exists to check a whole
    /// table up front, but only three sites call it.
    ///
    /// This and [`vertex`](Self::vertex) sit under every fan walk, so the
    /// bounds check here has been measured rather than argued about (Stanford
    /// Bunny decode, 30 interleaved runs per binary):
    ///
    /// - Spelling the same check as an explicit range test and a direct index
    ///   instead of `.get().copied().unwrap_or(..)` changes nothing (+0.2%,
    ///   inside the 0.4% that code layout moves between builds of identical
    ///   source). It is not the `Option` that costs.
    /// - Dropping the check via `get_unchecked` is worth **2.0%** of decode.
    ///   That is the standing price of the no-`unsafe` promise in SECURITY.md
    ///   on this path, and it is not recoverable by writing the check more
    ///   cleverly -- only by removing it, or by a table where the sentinel is
    ///   in range by construction.
    fn opposite_internal(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(OppositeInternal);
        self.opposite_corners
            .get(corner.0 as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX)
    }

    pub fn opposite(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(Opposite);
        // No sentinel test: the sentinel is `u32::MAX`, so it indexes past any
        // table this crate can build and `get` answers `None` for it exactly as
        // it does for a corner past the end. The test that used to stand here
        // ran on every one of the half-million calls a 69k-face decode makes.
        self.opposite_corners
            .get(corner.0 as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX)
    }

    /// The next corner within the same face.
    ///
    /// The wrap is a branch on purpose. Replacing it with `c + 1 - 3 * wraps`
    /// measured clearly slower end to end: the wrap lands on one
    /// corner in three in a fixed pattern the branch predictor learns, and the
    /// arithmetic form puts a multiply and a subtract on the dependency chain
    /// that every `swing_left`/`swing_right` waits on.
    pub fn next(&self, corner: CornerIndex) -> CornerIndex {
        if corner == INVALID_CORNER_INDEX {
            return corner;
        }
        CornerIndex(next_in_face(corner.0))
    }

    /// The previous corner within the same face. Mirror of [`next`](Self::next),
    /// branch and all.
    pub fn previous(&self, corner: CornerIndex) -> CornerIndex {
        if corner == INVALID_CORNER_INDEX {
            return corner;
        }
        CornerIndex(prev_in_face(corner.0))
    }

    /// The vertex at `corner`, or the invalid sentinel.
    ///
    /// Total for the same reason [`opposite`](Self::opposite) is: callers
    /// already handle the sentinel, so widening "invalid corner" to include
    /// "corner past the table" costs them nothing and removes a panic that a
    /// header count can reach.
    pub fn vertex(&self, corner: CornerIndex) -> VertexIndex {
        count_load!(Vertex);
        // As in `opposite`: the sentinel indexes past the map, so the lookup
        // already answers with the invalid vertex and the explicit test was
        // work on every call -- nine hundred thousand of them per decode here.
        self.corner_to_vertex_map
            .get(corner.0 as usize)
            .copied()
            .unwrap_or(INVALID_VERTEX_INDEX)
    }

    /// The vertex at the next corner of the same face: `vertex(next(corner))`
    /// in one lookup.
    ///
    /// The pair of this and [`vertex_before`](Self::vertex_before) is the
    /// commonest idiom in the crate -- the parallelogram predictors, the
    /// EdgeBreaker symbol arms and the degeneracy test all want two of the three
    /// vertices of a face given the third corner -- and spelled as a composition
    /// it costs a sentinel test on the way in that the bounds check on the way
    /// out already covers. Upstream carries the same consolidation as a standing
    /// TODO in `mesh_prediction_scheme_parallelogram_shared.h`.
    ///
    /// This is not the fusion that was tried and rejected at
    /// [`prediction_scheme_parallelogram`](crate::prediction_scheme_parallelogram):
    /// that one read the whole face triple as an array and handed it back
    /// through memory, and measured slower. This stays a scalar load.
    pub fn vertex_after(&self, corner: CornerIndex) -> VertexIndex {
        count_load!(VertexAfter);
        // `next_in_face` in the inner position: the sentinel lands past the map
        // and `get` answers `None`, exactly as `vertex(next(sentinel))` does.
        self.corner_to_vertex_map
            .get(next_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_VERTEX_INDEX)
    }

    /// The vertex at the previous corner of the same face:
    /// `vertex(previous(corner))` in one lookup. Mirror of
    /// [`vertex_after`](Self::vertex_after).
    pub fn vertex_before(&self, corner: CornerIndex) -> VertexIndex {
        count_load!(VertexBefore);
        self.corner_to_vertex_map
            .get(prev_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_VERTEX_INDEX)
    }

    pub fn face(&self, corner: CornerIndex) -> FaceIndex {
        if corner == INVALID_CORNER_INDEX {
            return crate::geometry_indices::INVALID_FACE_INDEX;
        }
        FaceIndex(corner.0 / 3)
    }

    pub fn first_corner(&self, face: FaceIndex) -> CornerIndex {
        CornerIndex(face.0 * 3)
    }

    /// Swings from a corner to the next corner sharing the same vertex in a counter-clockwise direction.
    /// Validate that every opposite corner pair corresponds to the same undirected edge.
    /// Returns true when all assigned opposites match edge endpoints.
    pub fn validate_opposite_edge_consistency(&self) -> bool {
        for c_idx in 0..self.num_corners() {
            let c = CornerIndex(c_idx as u32);
            let opp = self.opposite_internal(c);
            if opp == INVALID_CORNER_INDEX {
                continue;
            }
            let a = self.vertex_after(c).0;
            let b = self.vertex_before(c).0;
            let oa = self.vertex_after(opp).0;
            let ob = self.vertex_before(opp).0;
            if !((a == oa && b == ob) || (a == ob && b == oa)) {
                return false;
            }
        }
        true
    }

    /// Returns the corner on the left-adjacent face.
    /// C++: Opposite(Previous(corner))
    ///
    /// Written as one lookup rather than `opposite(previous(c))` for the reason
    /// [`vertex_after`](Self::vertex_after) is: the sentinel test inside
    /// `previous` asks a question the bounds check of the lookup answers anyway.
    pub fn left_corner(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(LeftCorner);
        self.opposite_corners
            .get(prev_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX)
    }

    /// Returns the corner on the right-adjacent face.
    /// C++: Opposite(Next(corner))
    pub fn right_corner(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(RightCorner);
        self.opposite_corners
            .get(next_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX)
    }

    /// Returns the corner on the adjacent face on the right that maps to
    /// the same vertex as the given corner.
    /// C++: Previous(Opposite(Previous(corner)))
    ///
    /// Both in-face steps drop their sentinel test here, and this is the one
    /// swing where that is free on the way out as well as on the way in:
    /// [`prev_in_face`] preserves the sentinel, so an opposite that came back
    /// invalid stays invalid through the final step. Three comparisons become
    /// one lookup, on a walk that runs for as long as a vertex has neighbours.
    pub fn swing_right(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(SwingRight);
        let opposite = self
            .opposite_corners
            .get(prev_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX);
        CornerIndex(prev_in_face(opposite.0))
    }

    /// Returns the corner on the left face that maps to the same vertex as the
    /// given corner.
    /// C++: Next(Opposite(Next(corner)))
    ///
    /// The mirror of [`swing_right`](Self::swing_right) cannot drop its outer
    /// test, and the asymmetry is load-bearing rather than an oversight:
    /// [`next_in_face`] answers `u32::MAX - 2` for the sentinel, which is fine
    /// as an index -- the lookup rejects it -- but wrong as an answer, because
    /// every fan walk in this crate ends on `== INVALID_CORNER_INDEX` and
    /// `u32::MAX - 2` is not that. So the inner step fuses and the outer one
    /// keeps its branch.
    pub fn swing_left(&self, corner: CornerIndex) -> CornerIndex {
        count_load!(SwingLeft);
        let opposite = self
            .opposite_corners
            .get(next_in_face(corner.0) as usize)
            .copied()
            .unwrap_or(INVALID_CORNER_INDEX);
        if opposite == INVALID_CORNER_INDEX {
            return INVALID_CORNER_INDEX;
        }
        CornerIndex(next_in_face(opposite.0))
    }

    /// Whether the fan around `v` fails to close: an isolated vertex, or one
    /// whose left-most corner cannot swing left. Port of C++
    /// `CornerTable::IsOnBoundary`.
    ///
    /// The definition is deliberately the cheap one rather than a walk of the
    /// whole fan looking for a missing opposite: `vertex_corners` holds the
    /// left-most corner, so a vertex is interior exactly when there is still a
    /// face further left. Three copies of this used to live in the decoder and
    /// the encoder, one of them open-coded inside a traversal; the question is
    /// about connectivity, so it belongs to the table that holds it.
    pub fn is_vertex_on_boundary(&self, v: VertexIndex) -> bool {
        let corner = self.left_most_corner(v);
        corner == INVALID_CORNER_INDEX || self.swing_left(corner) == INVALID_CORNER_INDEX
    }

    /// Breaks non-manifold edges caused by 1-ring folds around a vertex.
    ///
    /// Reports whether the vertex map was populated here, needs a separate
    /// rebuild, or could not be constructed because a fan walk failed.
    fn break_non_manifold_edges(&mut self, num_vertices: usize) -> VertexCornersStatus {
        // This function detects and breaks non-manifold edges that are caused by
        // folds in 1-ring neighborhood around a vertex. Non-manifold edges can occur
        // when the 1-ring surface around a vertex self-intersects in a common edge.
        // For example imagine a surface around a pivot vertex 0, where the 1-ring
        // is defined by vertices |1, 2, 3, 1, 4|. The surface passes edge <0, 1>
        // twice which would result in a non-manifold edge that needs to be broken.
        // For now all faces connected to these non-manifold edges are disconnected
        // resulting in open boundaries on the mesh. New vertices will be created
        // automatically for each new disjoint patch in the ComputeVertexCorners()
        // method.
        // Note that all other non-manifold edges are implicitly handled by the
        // function ComputeVertexCorners() that automatically creates new vertices
        // on disjoint 1-ring surface patches.

        let mut visited_corners = vec![false; self.num_corners()];

        // The edges seen so far around the current pivot, keyed by sink vertex
        // rather than held as a list scanned per edge: the scan below is linear
        // in the edges already seen, so on a mesh with a high-valence hub --
        // a fan, a cone, a stitched pole -- it is quadratic in that vertex's
        // valence, which dominates the whole table build.
        //
        // Only the first two entries per key are ever needed. The scan takes
        // the first entry whose corner differs from `opp_edge_corner`, and the
        // stored corners are distinct (one per corner visited around the
        // pivot), so at most the first can be the one that gets skipped.
        //
        // `stamp` scopes the table to one pivot walk without clearing it: an
        // entry belongs to the current walk only if its stamp matches. The
        // extra slot past `num_vertices` holds the invalid vertex, which the
        // list form compared like any other key.
        // Scratch for the left-swinging pass, reused across pivots.
        let mut left_walk: Vec<CornerIndex> = Vec::new();
        let invalid_slot = num_vertices;
        let invalid_slot_u32 = invalid_slot as u32;
        let mut sink_slots = vec![SinkSlot::default(); num_vertices + 1];
        let mut walk = 0_u32;
        // All valid vertex indices are `< num_vertices == invalid_slot`, while
        // `INVALID_VERTEX_INDEX` is `u32::MAX`, so clamping maps invalid to
        // `invalid_slot` without a branch.
        let slot_of = |v: VertexIndex| v.0.min(invalid_slot_u32) as usize;

        let mut populate_vertex_corners = self.num_degenerated_faces == 0;
        if populate_vertex_corners {
            self.num_original_vertices = num_vertices;
            self.vertex_corners.clear();
            self.vertex_corners
                .resize(num_vertices, INVALID_CORNER_INDEX);
        }

        loop {
            let mut mesh_connectivity_updated = false;
            for c in 0..self.num_corners() {
                let c_idx = CornerIndex(c as u32);
                if visited_corners[c] {
                    continue;
                }

                if walk == u32::MAX {
                    sink_slots.fill(SinkSlot::default());
                    walk = 1;
                } else {
                    walk += 1;
                }

                // First swing all the way to find the left-most corner connected to the
                // corner's vertex.
                //
                // The corners this pass walks are exactly the ones the pass
                // below re-walks in the opposite direction, so they are
                // recorded here and replayed there rather than swung twice.
                // `swing_right` is the exact inverse of `swing_left`:
                // `previous(next(o))` is `o`, `opposite` is an involution --
                // established by `compute_opposite_corners` and preserved
                // here, which only ever clears both directions of an edge --
                // and `previous(next(x))` is `x`. On a closed 1-ring the left
                // pass covers the whole ring, so this halves the swings; on a
                // boundary one it stops at the boundary and the replay is
                // short, which is why a ribbon was already the cheapest family
                // in this function.
                let mut first_c = c_idx;
                let mut current_c = c_idx;
                left_walk.clear();
                left_walk.push(c_idx);

                loop {
                    let next_c = self.swing_left(current_c);
                    if next_c == first_c
                        || next_c == INVALID_CORNER_INDEX
                        || visited_corners[next_c.0 as usize]
                    {
                        break;
                    }
                    if left_walk.len() >= self.num_corners() {
                        return VertexCornersStatus::Invalid;
                    }
                    current_c = next_c;
                    left_walk.push(next_c);
                }

                first_c = current_c;
                // Consumed from the end: `left_walk` holds the ring from the
                // pivot corner outwards to `first_c`, which is the order the
                // right-swinging pass visits it in, reversed.
                let mut replay = left_walk.len();

                if populate_vertex_corners {
                    let v = self.corner_to_vertex_map[c];
                    if let Some(slot) = self.vertex_corners.get_mut(v.0 as usize) {
                        if *slot == INVALID_CORNER_INDEX {
                            *slot = first_c;
                        } else {
                            // Non-manifold vertex (a second 1-ring fan on the
                            // same vertex): fall back to `compute_vertex_corners`
                            // to split it.
                            populate_vertex_corners = false;
                        }
                    } else {
                        populate_vertex_corners = false;
                    }
                }

                // Swing right from the first corner and check if all visited edges
                // are unique.
                let mut visits = 0;
                loop {
                    if visits >= self.num_corners() {
                        return VertexCornersStatus::Invalid;
                    }
                    visits += 1;
                    visited_corners[current_c.0 as usize] = true;

                    // Each new edge is defined by the pivot vertex (that is the same for
                    // all faces) and by the sink vertex (that is the |next| vertex from the
                    // currently processed pivot corner. I.e., each edge is uniquely defined
                    // by the sink vertex index.
                    let sink_c = self.next(current_c);
                    let sink_v = self.corner_to_vertex_map[sink_c.0 as usize];

                    // Corner that defines the edge on the face.
                    let edge_corner = self.previous(current_c);

                    // Look up the edges already seen around this pivot with the
                    // same sink vertex. Closing the loop needs no connectivity
                    // change, so an entry whose corner is `opp_edge_corner` is
                    // skipped and the next one with that sink vertex is taken.
                    let slot = &sink_slots[slot_of(sink_v)];
                    // The opposite lookup stays inside this branch, as it is in
                    // the list form: hoisting it out costs one load of
                    // `opposite_corners` per corner of the mesh, and the branch
                    // is taken only when a sink vertex repeats around the pivot.
                    let mut opp_edge_corner = INVALID_CORNER_INDEX;
                    let other_edge_corner = if slot.stamp == walk {
                        opp_edge_corner = self.opposite_internal(edge_corner);
                        if slot.corners[0] != opp_edge_corner {
                            Some(slot.corners[0])
                        } else if slot.corners[1] != INVALID_CORNER_INDEX {
                            Some(slot.corners[1])
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(other_edge_corner) = other_edge_corner {
                        // A non-manifold edge: break the connectivity on it.
                        let opp_other_edge_corner = self.opposite_internal(other_edge_corner);
                        if opp_edge_corner != INVALID_CORNER_INDEX {
                            self.opposite_corners[opp_edge_corner.0 as usize] =
                                INVALID_CORNER_INDEX;
                        }
                        if opp_other_edge_corner != INVALID_CORNER_INDEX {
                            self.opposite_corners[opp_other_edge_corner.0 as usize] =
                                INVALID_CORNER_INDEX;
                        }

                        self.opposite_corners[edge_corner.0 as usize] = INVALID_CORNER_INDEX;
                        self.opposite_corners[other_edge_corner.0 as usize] = INVALID_CORNER_INDEX;

                        // Because of the updated connectivity, not all corners connected to
                        // this vertex have been processed and we need to go over them again.
                        //
                        // The sweep restarts from corner zero, which bounds the
                        // function at O(corners * breaks) -- but the bound is
                        // not what it costs. A sweep does not stop at the first
                        // break, it goes on breaking everything it meets, so
                        // only the corners an aborted walk left unvisited need
                        // another sweep. `visited_corners` outlives the sweep,
                        // so those restarts skip rather than redo. A manifold
                        // mesh takes one sweep; the densest folded input this
                        // has been run against takes three, and the count does
                        // not grow with the mesh. Starting a repeated sweep past
                        // the visited prefix is therefore worth two scans of a
                        // bool array, which is below what a table build can
                        // measure.
                        mesh_connectivity_updated = true;
                        populate_vertex_corners = false;
                        break;
                    }

                    // Insert new sink vertex information <sink vertex index, edge corner>.
                    // `edge_corner` is `previous(current_c)`, computed above and
                    // unchanged since: nothing between the two reassigns the
                    // corner, and the only writes in between are on the arm that
                    // leaves the loop.
                    let key = self.corner_to_vertex_map[edge_corner.0 as usize];
                    let slot = &mut sink_slots[slot_of(key)];
                    if slot.stamp != walk {
                        slot.stamp = walk;
                        slot.corners[0] = sink_c;
                        slot.corners[1] = INVALID_CORNER_INDEX;
                    } else if slot.corners[1] == INVALID_CORNER_INDEX {
                        slot.corners[1] = sink_c;
                    }

                    if replay > 1 {
                        replay -= 1;
                        current_c = left_walk[replay - 1];
                    } else {
                        replay = 0;
                        current_c = self.swing_right(current_c);
                        if current_c == first_c || current_c == INVALID_CORNER_INDEX {
                            break;
                        }
                    }
                }
            }

            if !mesh_connectivity_updated {
                break;
            }
        }

        if populate_vertex_corners {
            VertexCornersStatus::Populated
        } else {
            self.vertex_corners.clear();
            VertexCornersStatus::NeedsRebuild
        }
    }

    fn compute_opposite_corners(&mut self, num_vertices: &mut usize) -> bool {
        self.num_degenerated_faces = 0;
        // Every link comes from the current map: a degenerate face gets none,
        // so one left over from a table's previous faces must not survive a
        // second `init`. A `resize` keeps the old entries when the corner count
        // is unchanged.
        self.opposite_corners.clear();
        self.opposite_corners
            .resize(self.num_corners(), INVALID_CORNER_INDEX);

        // 1. Count outgoing half-edges per vertex.
        //
        // How far the map reaches, as a branchless maximum so the pass
        // vectorizes. The invalid vertex is `u32::MAX`, so `+ 1` wraps it to
        // zero -- which never wins a maximum unless every entry is invalid,
        // and zero is the answer then too. That is exactly what skipping the
        // invalid entries said, without the test that stopped the fold from
        // being one.
        let num_vertices_seen = self
            .corner_to_vertex_map
            .iter()
            .map(|v| v.0.wrapping_add(1))
            .max()
            .unwrap_or(0) as usize;

        let mut num_corners_on_vertices = vec![0; num_vertices_seen];
        for &v1 in &self.corner_to_vertex_map {
            if v1 == INVALID_VERTEX_INDEX {
                continue;
            }
            let v1_val = v1.0 as usize;
            num_corners_on_vertices[v1_val] += 1;
        }

        // 2. Create storage for half-edges
        #[derive(Clone, Copy, Debug)]
        struct VertexEdgePair {
            sink_vert: VertexIndex,
            edge_corner: CornerIndex,
        }
        let mut vertex_edges = vec![
            VertexEdgePair {
                sink_vert: INVALID_VERTEX_INDEX,
                edge_corner: INVALID_CORNER_INDEX
            };
            self.num_corners()
        ];

        // 3. Compute offsets
        let mut vertex_offset = vec![0; num_corners_on_vertices.len()];
        let mut offset = 0;
        for i in 0..num_corners_on_vertices.len() {
            vertex_offset[i] = offset;
            offset += num_corners_on_vertices[i];
        }

        // 4. Connect half-edges
        //
        // Within a face, the corner after `local` and the one before it, as
        // tables, so the loop below needs no wrap arithmetic.
        // Walked a face at a time: the three vertices each corner needs are its
        // own face's, so reading the triple once replaces, per corner, the wrap
        // arithmetic in `next`/`previous` and three checked map lookups. Same
        // corners in the same order. `chunks_exact` also declines to invent a
        // face out of a map whose length is not a multiple of three, which the
        // per-corner form would have walked into.
        for (face, face_base) in self
            .corner_to_vertex_map
            .as_chunks::<3>()
            .0
            .iter()
            .copied()
            .zip((0..).step_by(3))
        {
            // A face with any repeated vertex is degenerated, and the condition
            // is symmetric in the three vertices, so one check covers all three
            // corners. Counted here, while the map still holds the vertices the
            // faces were built with -- compute_vertex_corners can split
            // non-manifold vertices afterwards, and the count written to the
            // stream header must be the pre-split one.
            if face[0] == face[1] || face[1] == face[2] || face[2] == face[0] {
                self.num_degenerated_faces += 1;
                continue;
            }
            for local in 0..3 {
                let c = face_base + local;
                let c_idx = CornerIndex(c as u32);
                let tip_v = face[local];
                let source_v = face[NEXT_LOCAL[local]];
                let sink_v = face[PREV_LOCAL[local]];

                // A vertex's half-edges occupy one contiguous run, so the search
                // and the removal below both work on that run sliced once
                // rather than indexing `vertex_edges` per entry.
                let sink_start = vertex_offset[sink_v.0 as usize];
                let sink_end = sink_start + num_corners_on_vertices[sink_v.0 as usize];

                // Search for the matching half-edge on the sink vertex, taking
                // the first match, as C++ does.
                let mut match_pos = None;
                for (i, entry) in vertex_edges[sink_start..sink_end].iter().enumerate() {
                    if entry.sink_vert == INVALID_VERTEX_INDEX {
                        break; // No matching half-edge on the sink vertex.
                    }
                    if entry.sink_vert == source_v {
                        if tip_v == self.vertex(entry.edge_corner) {
                            continue; // Don't connect mirrored faces.
                        }
                        match_pos = Some(sink_start + i);
                        break;
                    }
                }

                let Some(match_pos) = match_pos else {
                    // No opposite corner found; insert this half-edge into the
                    // first free slot on the source vertex.
                    let source_start = vertex_offset[source_v.0 as usize];
                    let source_end = source_start + num_corners_on_vertices[source_v.0 as usize];
                    for entry in vertex_edges[source_start..source_end].iter_mut() {
                        if entry.sink_vert == INVALID_VERTEX_INDEX {
                            entry.sink_vert = sink_v;
                            entry.edge_corner = c_idx;
                            break;
                        }
                    }
                    continue;
                };

                let opposite_c = vertex_edges[match_pos].edge_corner;

                // Remove the matched half-edge by shifting the entries after it
                // one slot down, stopping at the first unused one -- everything
                // past that is already unused, so shifting it would move
                // invalid over invalid. The trip count is a vertex valence, so
                // this stays a few inlined moves rather than a memmove call.
                let tail = &mut vertex_edges[match_pos..sink_end];
                let mut last = 0;
                for j in 1..tail.len() {
                    if tail[j].sink_vert == INVALID_VERTEX_INDEX {
                        break;
                    }
                    tail[last] = tail[j];
                    last = j;
                }
                tail[last].sink_vert = INVALID_VERTEX_INDEX;
                tail[last].edge_corner = INVALID_CORNER_INDEX;

                self.opposite_corners[c] = opposite_c;
                self.opposite_corners[opposite_c.0 as usize] = c_idx;
            }
        }

        *num_vertices = num_corners_on_vertices.len();
        true
    }

    /// The list-scanning form of [`CornerTable::break_non_manifold_edges`],
    /// kept as the differential oracle for the indexed one: it is upstream's
    /// shape, quadratic in vertex valence, and the two must agree on every
    /// opposite corner.
    #[cfg(test)]
    fn break_non_manifold_edges_by_list(&mut self) {
        let mut visited_corners = vec![false; self.num_corners()];
        let mut sink_vertices: Vec<(VertexIndex, CornerIndex)> = Vec::new();

        loop {
            let mut mesh_connectivity_updated = false;
            for c in 0..self.num_corners() {
                let c_idx = CornerIndex(c as u32);
                if visited_corners[c] {
                    continue;
                }
                sink_vertices.clear();

                let mut first_c = c_idx;
                let mut current_c = c_idx;
                loop {
                    let next_c = self.swing_left(current_c);
                    if next_c == first_c
                        || next_c == INVALID_CORNER_INDEX
                        || visited_corners[next_c.0 as usize]
                    {
                        break;
                    }
                    current_c = next_c;
                }
                first_c = current_c;

                loop {
                    visited_corners[current_c.0 as usize] = true;
                    let sink_c = self.next(current_c);
                    let sink_v = self.corner_to_vertex_map[sink_c.0 as usize];
                    let edge_corner = self.previous(current_c);
                    let mut vertex_connectivity_updated = false;

                    for attached_sink_vertex in &sink_vertices {
                        if attached_sink_vertex.0 == sink_v {
                            let other_edge_corner = attached_sink_vertex.1;
                            let opp_edge_corner = self.opposite_internal(edge_corner);
                            if opp_edge_corner == other_edge_corner {
                                continue;
                            }
                            let opp_other_edge_corner = self.opposite_internal(other_edge_corner);
                            if opp_edge_corner != INVALID_CORNER_INDEX {
                                self.opposite_corners[opp_edge_corner.0 as usize] =
                                    INVALID_CORNER_INDEX;
                            }
                            if opp_other_edge_corner != INVALID_CORNER_INDEX {
                                self.opposite_corners[opp_other_edge_corner.0 as usize] =
                                    INVALID_CORNER_INDEX;
                            }
                            self.opposite_corners[edge_corner.0 as usize] = INVALID_CORNER_INDEX;
                            self.opposite_corners[other_edge_corner.0 as usize] =
                                INVALID_CORNER_INDEX;
                            vertex_connectivity_updated = true;
                            break;
                        }
                    }

                    if vertex_connectivity_updated {
                        mesh_connectivity_updated = true;
                        break;
                    }

                    sink_vertices.push((
                        self.corner_to_vertex_map[self.previous(current_c).0 as usize],
                        sink_c,
                    ));

                    current_c = self.swing_right(current_c);
                    if current_c == first_c || current_c == INVALID_CORNER_INDEX {
                        break;
                    }
                }
            }

            if !mesh_connectivity_updated {
                break;
            }
        }
    }

    pub fn compute_vertex_corners(&mut self, mut num_vertices: usize) -> bool {
        if self.opposite_corners.len() != self.num_corners()
            || !self.num_corners().is_multiple_of(3)
        {
            return false;
        }
        self.num_original_vertices = num_vertices;
        self.vertex_corners
            .resize(num_vertices, INVALID_CORNER_INDEX);

        // Arrays for marking visited vertices and corners that allow us to detect
        // non-manifold vertices.
        let mut visited_vertices = vec![false; num_vertices];
        let mut visited_corners = vec![false; self.num_corners()];

        for f in 0..self.num_faces() {
            let first_face_corner = self.first_corner(FaceIndex(f as u32));

            // Check whether the face is degenerated. If so ignore it.
            if self.is_degenerated(FaceIndex(f as u32)) {
                continue;
            }

            for k in 0..3 {
                let c = CornerIndex(first_face_corner.0 + k);
                if visited_corners[c.0 as usize] {
                    continue;
                }

                let mut v = self.corner_to_vertex_map[c.0 as usize];

                // Note that one vertex maps to many corners; if the vertex was already
                // visited on another corner of the same original vertex, we must
                // create a new vertex (non-manifold handling).
                let mut is_non_manifold_vertex = false;
                if v == INVALID_VERTEX_INDEX || v.0 as usize >= visited_vertices.len() {
                    return false;
                }
                if visited_vertices[v.0 as usize] {
                    self.vertex_corners.push(INVALID_CORNER_INDEX);
                    visited_vertices.push(false);
                    v = VertexIndex(num_vertices as u32);
                    num_vertices += 1;
                    is_non_manifold_vertex = true;
                }

                // Mark the vertex as visited.
                visited_vertices[v.0 as usize] = true;

                // First swing all the way to the left and mark all corners on the way.
                // Vertex will eventually point to the left most corner (the corner from
                // which SwingLeft returns invalid - i.e., boundary corner).
                let mut act_c = c;
                while act_c != INVALID_CORNER_INDEX {
                    let Some(seen) = visited_corners.get_mut(act_c.0 as usize) else {
                        return false;
                    };
                    if std::mem::replace(seen, true) {
                        return false;
                    }
                    // Vertex will eventually point to the left most corner.
                    self.vertex_corners[v.0 as usize] = act_c;
                    if is_non_manifold_vertex {
                        // Update vertex index in the corresponding face.
                        self.corner_to_vertex_map[act_c.0 as usize] = v;
                    }
                    act_c = self.swing_left(act_c);
                    if act_c == c {
                        break; // Full circle reached.
                    }
                }

                if act_c == INVALID_CORNER_INDEX {
                    // If we have reached an open boundary we need to swing right from the
                    // initial corner to mark all corners in the opposite direction.
                    act_c = self.swing_right(c);
                    while act_c != INVALID_CORNER_INDEX {
                        let Some(seen) = visited_corners.get_mut(act_c.0 as usize) else {
                            return false;
                        };
                        if std::mem::replace(seen, true) {
                            return false;
                        }
                        if is_non_manifold_vertex {
                            // Update vertex index in the corresponding face.
                            self.corner_to_vertex_map[act_c.0 as usize] = v;
                        }
                        act_c = self.swing_right(act_c);
                    }
                }
            }
        }

        // Count the number of isolated (unprocessed) vertices.
        self.num_isolated_vertices = 0;
        for visited in visited_vertices {
            if !visited {
                self.num_isolated_vertices += 1;
            }
        }

        true
    }

    /// Validates basic corner-table invariants. Returns true if all checks pass.
    /// Note: this is an O(N) check intended for debug builds only (invoked via debug_assert!).
    pub fn validate_invariants(&self) -> bool {
        if self.opposite_corners.len() != self.num_corners() {
            return false;
        }
        // Opposite corner symmetry: opposite(opposite(c)) == c or INVALID
        for c in 0..self.num_corners() {
            let ci = CornerIndex(c as u32);
            let o = self.opposite_internal(ci);
            if o == ci || (o != INVALID_CORNER_INDEX && self.opposite_internal(o) != ci) {
                debug_log!(
                    "CornerTable invariant failed: opposite(opposite({})) != {} (got {})",
                    c,
                    c,
                    self.opposite_internal(o).0
                );
                return false;
            }
        }

        // Non-degenerated faces must have valid vertex mappings
        for f in 0..self.num_faces() {
            let face = FaceIndex(f as u32);
            if self.is_degenerated(face) {
                continue;
            }
            let c0 = self.first_corner(face);
            if self.vertex(c0) == INVALID_VERTEX_INDEX
                || self.vertex_after(c0) == INVALID_VERTEX_INDEX
                || self.vertex_before(c0) == INVALID_VERTEX_INDEX
            {
                debug_log!(
                    "CornerTable invariant failed: face {} contains INVALID vertex mapping",
                    f
                );
                return false;
            }
        }

        // vertex_corners must reference the expected vertex
        for v in 0..self.vertex_corners.len() {
            let c = self.vertex_corners[v];
            if c == INVALID_CORNER_INDEX {
                continue;
            }
            if self.vertex(c) != VertexIndex(v as u32) {
                debug_log!("CornerTable invariant failed: vertex_corners[{}] -> corner {} maps to vertex {}", v, c.0, self.vertex(c).0);
                return false;
            }
        }

        true
    }

    /// Number of incident edges, zero for an isolated vertex, or -1 if
    /// the fan walk fails or the count cannot be represented.
    pub fn valence(&self, v: VertexIndex) -> i32 {
        let mut valence = 0usize;
        let start_corner = self.left_most_corner(v);
        if start_corner == INVALID_CORNER_INDEX {
            return 0;
        }
        let mut act_c = start_corner;
        loop {
            if self.visit_fan_corner(act_c, &mut valence).is_err() {
                return -1;
            }
            act_c = self.swing_right(act_c);
            if act_c == start_corner {
                break;
            }
            if act_c == INVALID_CORNER_INDEX {
                // If we are on a boundary we need to add 1 to the valence (one extra edge).
                valence = valence.saturating_add(1);
                break;
            }
        }
        i32::try_from(valence).unwrap_or(-1)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_fans_are_rejected_during_rebuild_and_valence() {
        for (first, second, target) in [(2, 5, 4), (1, 4, 5), (2, 5, 10), (1, 4, 10)] {
            let mut table = CornerTable::new(2);
            for (i, v) in [0, 1, 2, 0, 2, 3].into_iter().enumerate() {
                table.map_corner_to_vertex(CornerIndex(i as u32), VertexIndex(v));
            }
            table.vertex_corners = vec![CornerIndex(0)];
            table.set_opposite(CornerIndex(first), CornerIndex(target));
            table.set_opposite(CornerIndex(second), CornerIndex(target));
            if first == 2 {
                assert_eq!(table.valence(VertexIndex(0)), -1);
            }
            assert!(!table.compute_vertex_corners(4));
        }
    }

    #[test]
    fn valence_counts_boundary_edges_and_isolated_vertices() {
        let mut table = CornerTable::default();
        assert!(table.init(&[[0, 1, 2], [0, 2, 3], [0, 3, 1]].map(|f| f.map(VertexIndex))));
        assert_eq!(table.valence(VertexIndex(0)), 3);
        assert_eq!(table.valence(VertexIndex(1)), 3);
        let isolated = table.add_new_vertex();
        assert_eq!(table.valence(isolated), 0);
        table.set_opposite(CornerIndex(0), CornerIndex(0));
        assert!(!table.validate_invariants());
    }

    /// Pairs of face lists with the same corner count, the second all
    /// degenerate: links between the first's faces would fit the second's
    /// corners if any survived.
    const REUSED_FACES: [[[u32; 3]; 3]; 2] = [
        [[0, 1, 3], [0, 2, 1], [0, 3, 2]],
        [[1, 1, 1], [1, 2, 1], [1, 3, 1]],
    ];
    const REUSED_FACES_2: [[[u32; 3]; 3]; 2] = [
        [[1, 3, 0], [1, 0, 2], [0, 3, 2]],
        [[1, 3, 1], [1, 0, 1], [2, 3, 2]],
    ];

    fn faces_of(faces: [[u32; 3]; 3]) -> [[VertexIndex; 3]; 3] {
        faces.map(|face| face.map(VertexIndex))
    }

    /// `init` describes the faces it is given and nothing else: a table that
    /// held other faces before ends up equal to a fresh one.
    #[test]
    fn init_on_a_reused_table_matches_a_fresh_one() {
        for [initial, replacement] in [REUSED_FACES, REUSED_FACES_2] {
            let mut reused = CornerTable::new(0);
            assert!(reused.init(&faces_of(initial)));
            assert!(reused.init(&faces_of(replacement)));

            let mut fresh = CornerTable::new(0);
            assert!(fresh.init(&faces_of(replacement)));

            assert_eq!(reused.opposite_corners, fresh.opposite_corners);
            assert_eq!(reused.vertex_corners, fresh.vertex_corners);
            assert_eq!(reused.corner_to_vertex_map, fresh.corner_to_vertex_map);
        }
    }

    /// A table built from faces pairs reversed half-edges, so each right
    /// swing inserts the sink just looked up, and a repeated sink either
    /// breaks the walk or closes it: the second entry of a sink slot is
    /// never read. Opposite links that disagree with the vertex map -- the
    /// first faces' links over the second faces' vertices -- do reach it,
    /// and there the indexed form has to answer as the list form does.
    #[test]
    fn break_non_manifold_edges_reads_a_second_sink_entry_as_the_list_form() {
        for ([initial, replacement], edge, expected_opposite) in [
            // Around 0, corners 3 and 6 both record sink 1. Corner 0 skips
            // the first entry (4) and breaks against the second (7).
            (REUSED_FACES, 2, INVALID_CORNER_INDEX),
            // The walk from 0 records sink 1 twice. The walk from 2 closes on
            // sink 1 and must ignore the earlier walk's second entry.
            (REUSED_FACES_2, 1, CornerIndex(5)),
        ] {
            let mut indexed = CornerTable::new(0);
            assert!(indexed.init(&faces_of(initial)));
            let faces = faces_of(replacement);
            indexed.corner_to_vertex_map = faces.as_flattened().to_vec();
            indexed.num_degenerated_faces = faces
                .iter()
                .filter(|[a, b, c]| a == b || b == c || a == c)
                .count();
            let num_vertices = 4;

            let mut by_list = indexed.clone();
            indexed.break_non_manifold_edges(num_vertices);
            by_list.break_non_manifold_edges_by_list();

            assert_eq!(indexed.opposite_corners, by_list.opposite_corners);
            assert_eq!(indexed.opposite_corners[edge], expected_opposite);
        }
    }

    /// Random triangle soups over a handful of vertices produce exactly the
    /// folded 1-rings `break_non_manifold_edges` exists for, so the indexed
    /// form and upstream's list form are compared on every one of them.
    #[test]
    fn break_non_manifold_edges_matches_the_list_form() {
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };

        let mut cases_that_broke_an_edge = 0;
        for num_vertices in [4_u32, 5, 6, 8] {
            for _ in 0..250 {
                let faces: Vec<[VertexIndex; 3]> = (0..40)
                    .map(|_| {
                        [
                            VertexIndex((next() % num_vertices as u64) as u32),
                            VertexIndex((next() % num_vertices as u64) as u32),
                            VertexIndex((next() % num_vertices as u64) as u32),
                        ]
                    })
                    .collect();

                let mut indexed = CornerTable::new(faces.len());
                indexed
                    .corner_to_vertex_map
                    .extend_from_slice(faces.as_flattened());
                let mut num_vertices_seen = 0;
                assert!(indexed.compute_opposite_corners(&mut num_vertices_seen));

                let mut by_list = indexed.clone();
                let before = indexed.opposite_corners.clone();

                let vertex_corners_status = indexed.break_non_manifold_edges(num_vertices_seen);
                by_list.break_non_manifold_edges_by_list();

                assert_eq!(indexed.opposite_corners, by_list.opposite_corners);
                if vertex_corners_status == VertexCornersStatus::Populated {
                    assert!(by_list.compute_vertex_corners(num_vertices_seen));
                    assert_eq!(indexed.vertex_corners, by_list.vertex_corners);
                    assert_eq!(indexed.corner_to_vertex_map, by_list.corner_to_vertex_map);
                }
                if indexed.opposite_corners != before {
                    cases_that_broke_an_edge += 1;
                }
            }
        }

        assert!(
            cases_that_broke_an_edge > 100,
            "the soups exercised the breaking path only {cases_that_broke_an_edge} times"
        );

        // Clean manifold grids (open grids + closed torus grids) have zero
        // degenerate faces and zero non-manifold edges, so they reliably
        // exercise the fast path where `break_non_manifold_edges` populates
        // `vertex_corners` itself.
        let mut cases_with_ready_vertex_corners = 0;
        for (rows, cols, closed) in [
            (2u32, 2u32, false),
            (3, 4, false),
            (5, 5, false),
            (4, 4, true),
            (6, 5, true),
        ] {
            let mut faces: Vec<[VertexIndex; 3]> = Vec::new();
            let v_rows = if closed { rows } else { rows + 1 };
            let v_cols = if closed { cols } else { cols + 1 };
            for r in 0..rows {
                for c in 0..cols {
                    let r1 = (r + 1) % v_rows;
                    let c1 = (c + 1) % v_cols;
                    let v00 = VertexIndex(r * v_cols + c);
                    let v10 = VertexIndex(r1 * v_cols + c);
                    let v01 = VertexIndex(r * v_cols + c1);
                    let v11 = VertexIndex(r1 * v_cols + c1);
                    faces.push([v00, v10, v11]);
                    faces.push([v00, v11, v01]);
                }
            }
            let mut indexed = CornerTable::new(0);
            indexed
                .corner_to_vertex_map
                .extend_from_slice(faces.as_flattened());
            let mut num_vertices_seen = 0;
            assert!(indexed.compute_opposite_corners(&mut num_vertices_seen));

            let mut by_list = indexed.clone();
            let vertex_corners_status = indexed.break_non_manifold_edges(num_vertices_seen);
            assert_eq!(
                vertex_corners_status,
                VertexCornersStatus::Populated,
                "clean manifold grid ({rows}x{cols}, closed={closed}) should populate vertex_corners"
            );
            cases_with_ready_vertex_corners += 1;

            by_list.break_non_manifold_edges_by_list();
            assert!(by_list.compute_vertex_corners(num_vertices_seen));
            assert_eq!(indexed.opposite_corners, by_list.opposite_corners);
            assert_eq!(indexed.vertex_corners, by_list.vertex_corners);
            assert_eq!(indexed.corner_to_vertex_map, by_list.corner_to_vertex_map);
        }
        assert_eq!(cases_with_ready_vertex_corners, 5);
    }

    use super::*;

    /// A corner past the end of the table answers with the invalid sentinel
    /// instead of panicking.
    ///
    /// Every other accessor here funnels through these two, and the corners
    /// reaching them come from decoded connectivity: the traversal walks
    /// wherever the stream tells it to, and `is_index_consistent` -- the
    /// whole-table check that would rule this out -- is called at three sites,
    /// not at every entry point.
    #[test]
    fn a_corner_past_the_table_is_invalid_rather_than_a_panic() {
        let table = CornerTable {
            corner_to_vertex_map: vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)],
            opposite_corners: vec![INVALID_CORNER_INDEX; 3],
            vertex_corners: vec![CornerIndex(0), CornerIndex(1), CornerIndex(2)],
            ..Default::default()
        };

        // In range, for contrast: these are real answers.
        assert_eq!(table.vertex(CornerIndex(2)), VertexIndex(2));
        assert_eq!(table.opposite(CornerIndex(2)), INVALID_CORNER_INDEX);

        // One past the end, and far past it.
        for corner in [CornerIndex(3), CornerIndex(u32::MAX - 1)] {
            assert_eq!(table.vertex(corner), INVALID_VERTEX_INDEX, "{corner:?}");
            assert_eq!(table.opposite(corner), INVALID_CORNER_INDEX, "{corner:?}");
        }
    }

    /// The two in-face helpers answer the public accessors on every corner, and
    /// part on the sentinel in the two different ways their callers rely on.
    #[test]
    fn in_face_helpers_agree_with_the_accessors_and_part_on_the_sentinel() {
        let table = CornerTable::default();
        for corner in 0..3000u32 {
            let c = CornerIndex(corner);
            assert_eq!(next_in_face(corner), table.next(c).0, "next {corner}");
            assert_eq!(prev_in_face(corner), table.previous(c).0, "prev {corner}");
        }

        // `previous` preserves the sentinel, so `prev_in_face` may stand in the
        // outer position of a swing.
        assert_eq!(prev_in_face(INVALID_CORNER_INDEX.0), INVALID_CORNER_INDEX.0);

        // `next_in_face` does not: it lands past any table instead, which the
        // bounds check of an inner-position `get` turns back into the sentinel.
        assert_ne!(next_in_face(INVALID_CORNER_INDEX.0), INVALID_CORNER_INDEX.0);
        assert_eq!(next_in_face(INVALID_CORNER_INDEX.0), u32::MAX - 2);
    }

    /// The six fused accessors answer exactly what the compositions they
    /// replaced answered, on every input class that reaches them: a corner in
    /// range, a corner past the end, the sentinel, and -- because a table is
    /// grown a face at a time and a malformed stream can stop it mid-face -- a
    /// table whose corner count is not a multiple of three.
    #[test]
    fn the_fused_accessors_answer_what_the_compositions_answered() {
        for corner_count in [3usize, 6, 7, 8] {
            let table = CornerTable {
                corner_to_vertex_map: (0..corner_count)
                    .map(|i| VertexIndex(i as u32 % 5))
                    .collect(),
                opposite_corners: (0..corner_count)
                    .map(|i| {
                        if i % 3 == 0 {
                            INVALID_CORNER_INDEX
                        } else {
                            CornerIndex((corner_count - i) as u32 - 1)
                        }
                    })
                    .collect(),
                vertex_corners: vec![CornerIndex(0); 5],
                ..Default::default()
            };

            let mut corners: Vec<CornerIndex> =
                (0..corner_count as u32 + 3).map(CornerIndex).collect();
            corners.push(INVALID_CORNER_INDEX);
            corners.push(CornerIndex(u32::MAX - 1));

            for c in corners {
                let what = format!("corner {c:?} of {corner_count}");
                assert_eq!(
                    table.vertex_after(c),
                    table.vertex(table.next(c)),
                    "vertex_after, {what}"
                );
                assert_eq!(
                    table.vertex_before(c),
                    table.vertex(table.previous(c)),
                    "vertex_before, {what}"
                );
                assert_eq!(
                    table.right_corner(c),
                    table.opposite(table.next(c)),
                    "right_corner, {what}"
                );
                assert_eq!(
                    table.left_corner(c),
                    table.opposite(table.previous(c)),
                    "left_corner, {what}"
                );
                assert_eq!(
                    table.swing_right(c),
                    table.previous(table.opposite(table.previous(c))),
                    "swing_right, {what}"
                );
                assert_eq!(
                    table.swing_left(c),
                    table.next(table.opposite(table.next(c))),
                    "swing_left, {what}"
                );
            }
        }
    }

    #[test]
    fn is_index_consistent_accepts_valid_and_rejects_malformed() {
        // A single triangle: 3 corners, 3 vertices, no opposites.
        let ct = CornerTable {
            corner_to_vertex_map: vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)],
            opposite_corners: vec![INVALID_CORNER_INDEX; 3],
            vertex_corners: vec![CornerIndex(0), CornerIndex(1), CornerIndex(2)],
            ..Default::default()
        };
        assert!(ct.is_index_consistent());

        // Vertex index beyond num_vertices (vertex_corners.len()).
        let mut bad_vertex = ct.clone();
        bad_vertex.corner_to_vertex_map[2] = VertexIndex(3);
        assert!(!bad_vertex.is_index_consistent());

        // The sentinel is not an out-of-range index; a corner may carry it.
        let mut sentinel_vertex = ct.clone();
        sentinel_vertex.corner_to_vertex_map[1] = INVALID_VERTEX_INDEX;
        assert!(sentinel_vertex.is_index_consistent());

        // Opposite-corner index beyond num_corners.
        let mut bad_opposite = ct.clone();
        bad_opposite.opposite_corners[0] = CornerIndex(99);
        assert!(!bad_opposite.is_index_consistent());

        // Opposite map length not matching the corner count.
        let mut bad_len = ct.clone();
        bad_len.opposite_corners.pop();
        assert!(!bad_len.is_index_consistent());
    }

    /// The scan compares unsigned values through a signed instruction, by
    /// biasing both sides by 2^31. Every existing case above lives in the
    /// first few integers, where a sign-blind implementation agrees with a
    /// correct one; these are the values that tell them apart -- either side
    /// of 2^31, and the sentinel, which must keep passing because wrapping
    /// past it is how "no vertex" is spelled.
    #[test]
    fn is_index_consistent_separates_high_indices_from_the_sentinel() {
        let ct = CornerTable {
            corner_to_vertex_map: vec![VertexIndex(0), VertexIndex(1), VertexIndex(2)],
            opposite_corners: vec![INVALID_CORNER_INDEX; 3],
            vertex_corners: vec![CornerIndex(0), CornerIndex(1), CornerIndex(2)],
            ..Default::default()
        };

        // A signed reading of these is negative, so a scan that forgot to
        // bias would rank them below a three-vertex bound and accept them.
        for high in [0x8000_0000, 0x8000_0001, 0xFFFF_FFFE, u32::MAX - 1] {
            let mut bad = ct.clone();
            bad.corner_to_vertex_map[1] = VertexIndex(high);
            assert!(
                !bad.is_index_consistent(),
                "vertex {high:#x} is past a three-vertex bound"
            );

            let mut bad_opp = ct.clone();
            bad_opp.opposite_corners[1] = CornerIndex(high);
            assert!(
                !bad_opp.is_index_consistent(),
                "opposite corner {high:#x} is past a three-corner bound"
            );
        }

        // And the sentinel itself still passes at both extremes of the bound.
        let mut sentinel = ct.clone();
        sentinel.corner_to_vertex_map = vec![INVALID_VERTEX_INDEX; 3];
        assert!(sentinel.is_index_consistent());

        // The bound's own edge: the last valid index passes, the next fails.
        let mut edge = ct.clone();
        edge.corner_to_vertex_map[0] = VertexIndex(2);
        assert!(edge.is_index_consistent());
        edge.corner_to_vertex_map[0] = VertexIndex(3);
        assert!(!edge.is_index_consistent());
    }

    #[test]
    fn init_fused_vertex_corners_matches_unfused_build() {
        let f = |a, b, c| [VertexIndex(a), VertexIndex(b), VertexIndex(c)];
        // Each case says whether the fused pass fills `vertex_corners` itself
        // (`true`) or leaves it to `compute_vertex_corners`, so the comparison
        // below covers both routes rather than only the fallback.
        let cases: &[(&str, bool, Vec<[VertexIndex; 3]>)] = &[
            // Closed manifold tetrahedron.
            (
                "closed_tetrahedron",
                true,
                vec![f(0, 1, 2), f(0, 2, 3), f(0, 3, 1), f(1, 3, 2)],
            ),
            // Open-boundary grid with an isolated vertex gap (vertex 2 unused).
            (
                "open_boundary_with_isolated",
                true,
                vec![f(0, 1, 3), f(1, 4, 3), f(3, 4, 5), f(4, 6, 5)],
            ),
            // Folded 1-ring (non-manifold edge <0, 1> traversed twice).
            (
                "non_manifold_edge",
                false,
                vec![f(0, 1, 2), f(0, 2, 3), f(0, 3, 1), f(0, 1, 4)],
            ),
            // Non-manifold vertex (two disjoint fans sharing vertex 0).
            (
                "non_manifold_vertex",
                false,
                vec![f(0, 1, 2), f(0, 2, 3), f(0, 4, 5), f(0, 5, 6)],
            ),
            // Degenerate face mixed with manifold triangles.
            (
                "degenerate_face",
                false,
                vec![f(0, 1, 2), f(1, 1, 2), f(2, 1, 3)],
            ),
        ];

        for (name, fused_fills_vertex_corners, faces) in cases {
            let mut probe = CornerTable::new(faces.len());
            probe.corner_to_vertex_map.clear();
            probe
                .corner_to_vertex_map
                .extend_from_slice(faces.as_flattened());
            let mut num_probe_vertices = 0;
            assert!(probe.compute_opposite_corners(&mut num_probe_vertices));
            assert_eq!(
                probe.break_non_manifold_edges(num_probe_vertices)
                    == VertexCornersStatus::Populated,
                *fused_fills_vertex_corners,
                "{name}: fused vertex_corners route"
            );

            let mut fused = CornerTable::new(faces.len());
            assert!(fused.init(faces), "{name}: fused init failed");

            let mut unfused = CornerTable::new(faces.len());
            unfused.corner_to_vertex_map.clear();
            unfused
                .corner_to_vertex_map
                .extend_from_slice(faces.as_flattened());
            let mut num_vertices = 0;
            assert!(unfused.compute_opposite_corners(&mut num_vertices));
            unfused.break_non_manifold_edges_by_list();
            assert!(unfused.compute_vertex_corners(num_vertices));
            unfused.num_isolated_vertices = unfused
                .vertex_corners
                .iter()
                .filter(|&&c| c == INVALID_CORNER_INDEX)
                .count();

            assert_eq!(
                fused.corner_to_vertex_map, unfused.corner_to_vertex_map,
                "{name}: corner_to_vertex_map mismatch"
            );
            assert_eq!(
                fused.opposite_corners, unfused.opposite_corners,
                "{name}: opposite_corners mismatch"
            );
            assert_eq!(
                fused.vertex_corners, unfused.vertex_corners,
                "{name}: vertex_corners mismatch"
            );
            assert_eq!(
                fused.num_original_vertices, unfused.num_original_vertices,
                "{name}: num_original_vertices mismatch"
            );
            assert_eq!(
                fused.num_degenerated_faces, unfused.num_degenerated_faces,
                "{name}: num_degenerated_faces mismatch"
            );
            assert_eq!(
                fused.num_isolated_vertices, unfused.num_isolated_vertices,
                "{name}: num_isolated_vertices mismatch"
            );
        }
    }
}
