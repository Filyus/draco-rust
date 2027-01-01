# Performance Log

The round-by-round record behind the figures in
[`PERFORMANCE.md`](PERFORMANCE.md): what was tried, what it measured, and
whether it was kept. Everything that did not work is here on purpose. A round
that measured to nothing is the most expensive kind of result to reproduce by
accident, so it is written down at the same length as one that landed.

**Read the index before starting an optimization round.** If the idea already
appears there as `null` or `rejected`, the question is not whether to try it
but whether anything has changed since -- the round says what was measured and
against which reference, which is what makes that answerable.

Three documents divide the work:

- [`PERFORMANCE.md`](PERFORMANCE.md) -- what is true now, and the harnesses
  that measure it.
- [`TRICKS.md`](TRICKS.md) -- the patterns worth reusing, stated so they
  transfer to another codebase.
- this file -- the specific attempts, with their numbers and their verdicts.

A round graduates into `TRICKS.md` when it produced a pattern that generalizes;
it stays here either way. Landing a headline figure in `PERFORMANCE.md` does
not remove the round from this log.

**Figures here are pinned to the moment they were taken.** Each round names its
reference build, its machine and usually its commit, and it is not updated
afterwards -- a round is a record of an experiment, not a gauge of current
state. Sections whose C++ side is the patched checkout described in
`PERFORMANCE.md` are marked as such and cannot be compared with a pristine-build
figure at all.

## Verdicts

`landed` -- kept, measured to help. `null` -- measured, effect not resolvable.
`rejected` -- tried, deliberately not kept. `retracted` -- an earlier claim
here was withdrawn. `diagnostic` -- measured only, no change proposed.

172 rounds: 121 landed, 23 diagnostic, 15 null, 8 retracted, 5 rejected.

| Round | Verdict | Headline |
| --- | --- | ---: |
| [Against The 2026-07-31 Figures](#against-the-2026-07-31-figures) | retracted | `7-18%` |
| [What The 2.0 Optimization Series Changed](#what-the-20-optimization-series-changed) | retracted | `11%` |
| [The 2026-08-18 Round, Including What Did Not Work](#the-2026-08-18-round-including-what-did-not-work) | landed | `8.7%` |
| [The Corner-Table Access Refactor](#the-corner-table-access-refactor) | landed | `4-5%` |
| [Round Two: A Traversal Nobody Read](#round-two-a-traversal-nobody-read) | landed | `11-13%` |
| [Round Three: The Same Table, Checked Twice](#round-three-the-same-table-checked-twice) | landed | `1.8-2.1%` |
| [Round Four: The Allocator, Not The Bytes](#round-four-the-allocator-not-the-bytes) | diagnostic | `20-30%` |
| [Source-Level Follow-Up: Audited, Not A Win](#source-level-follow-up-audited-not-a-win) | null | `12 sites, 0 fixed` |
| [Round Five: The Table Nobody Reserved](#round-five-the-table-nobody-reserved) | landed | `3.0-3.4%` |
| [Round Six: A Corner Nobody Wanted](#round-six-a-corner-nobody-wanted) | landed | `2.5%` |
| [A Source-Level Follow-Up, Audited -- Not A Win](#a-source-level-follow-up-audited-not-a-win) | null | `0.0-0.4%` |
| [The Same Fusion, Two More Predictors](#the-same-fusion-two-more-predictors) | null | -- |
| [The Same Bug, A Smaller Table](#the-same-bug-a-smaller-table) | null | `77 -> 65 allocations` |
| [The Traversal Nobody Thought Was The Default](#the-traversal-nobody-thought-was-the-default) | landed | `0.5-0.8%` |
| [The Encoder's Turn: Dead State And Unreserved Symbols](#the-encoders-turn-dead-state-and-unreserved-symbols) | landed | `6.1-6.5%` |
| [What The Encoder Actually Spends Its Time On](#what-the-encoder-actually-spends-its-time-on) | null | `+0.05%` |
| [The Biggest Stage Is Not The Gap](#the-biggest-stage-is-not-the-gap) | diagnostic | `1.2x` |
| [The Sweep For What The Lint Cannot See](#the-sweep-for-what-the-lint-cannot-see) | landed | `139 KB` |
| [And The Whole Encode, Against A Reference Pinned On Purpose](#and-the-whole-encode-against-a-reference-pinned-on-purpose) | retracted | `0.90x -> 1.05-1.38x` |
| [Splitting The Other Half, And Where The Sweep's Gap Actually Was](#splitting-the-other-half-and-where-the-sweeps-gap-actually-was) | landed | `12.2-12.8%` |
| [The Fan's Quadratic Stage Was Not The One Predicted](#the-fans-quadratic-stage-was-not-the-one-predicted) | landed | `15,679 -> 886 us` |
| [The Restart Upstream's TODO Points At, Tried And Rejected](#the-restart-upstreams-todo-points-at-tried-and-rejected) | rejected | `3 sweeps` |
| [One Run For The Whole Matrix](#one-run-for-the-whole-matrix) | retracted | `0.90x -> 0.98-1.04x` |
| [The Diagnostic Pass, Run Once For Everything](#the-diagnostic-pass-run-once-for-everything) | diagnostic | `19,541 allocations per encode` |
| [One Allocation Per Vertex, On The One Family That Was Behind](#one-allocation-per-vertex-on-the-one-family-that-was-behind) | landed | `-14 to -16%` |
| [Four Bools On The Heap, Once Per Vertex](#four-bools-on-the-heap-once-per-vertex) | landed | `-6.6 to -13.8%` |
| [The Ring Walked Twice, And A Ceiling Estimated Wrong](#the-ring-walked-twice-and-a-ceiling-estimated-wrong) | landed | `-13.2%` |
| [The Surplus Was Mine, And Splitting The Counter Found It](#the-surplus-was-mine-and-splitting-the-counter-found-it) | landed | `45,314 loads removed` |
| [The Fold, Sized First And Rewritten Twice](#the-fold-sized-first-and-rewritten-twice) | landed | `-12%` |
| [Decode, Re-Taken Against A Pinned Reference -- And It Is Behind](#decode-re-taken-against-a-pinned-reference-and-it-is-behind) | retracted | `0.84-0.94x` |
| [Decode's Gap Is Not Work: The Load Counts Are At Parity](#decodes-gap-is-not-work-the-load-counts-are-at-parity) | diagnostic | `199,211 loads, exact parity` |
| [Allocation Pressure In The Core, Independent Of Who Wins The Allocator](#allocation-pressure-in-the-core-independent-of-who-wins-the-allocator) | null | `57 -> 54 allocations` |
| [How Much Of Decode's Gap Is The Allocator: About Half, And All Of The Variance](#how-much-of-decodes-gap-is-the-allocator-about-half-and-all-of-the-variance) | diagnostic | `4.3-7.1%` |
| [Where Decode's Time Actually Is, And Two Symbols That Lie](#where-decodes-time-actually-is-and-two-symbols-that-lie) | diagnostic | `~15%` |
| [The Setup Nobody Had Split, Split](#the-setup-nobody-had-split-split) | landed | `-1.9%` |
| [Bytes, Not Count: What The C++ Allocator Actually Pays For](#bytes-not-count-what-the-c-allocator-actually-pays-for) | landed | `-4.6%` |
| [In-Place Prediction: The Values Buffer Folds Into The Corrections](#in-place-prediction-the-values-buffer-folds-into-the-corrections) | landed | `-8%` |
| [The dhat Round: Reserves Undershooting The Entropy Floor](#the-dhat-round-reserves-undershooting-the-entropy-floor) | landed | `-4 to -6%` |
| [Speed 0, Decomposed At Last](#speed-0-decomposed-at-last) | diagnostic | `~30 us` |
| [Callgrind, Both Sides: The Gap Is Connectivity, Not Attributes](#callgrind-both-sides-the-gap-is-connectivity-not-attributes) | landed | `-17%` |
| [The Release Profile Nobody Had Set](#the-release-profile-nobody-had-set) | landed | `1.04x -> 1.10x` |
| [The Raw Symbol Run, Decoded Against Hoisted Tables](#the-raw-symbol-run-decoded-against-hoisted-tables) | landed | `-37.5%` |
| [Encode, Split By Stage At Last -- And The Gap Is Quantization](#encode-split-by-stage-at-last-and-the-gap-is-quantization) | landed | `-8.1%` |
| [The Ribbon's Encode Excess, Accounted For -- Including Two Nulls](#the-ribbons-encode-excess-accounted-for-including-two-nulls) | landed | `-31%` |
| [The Work Only One Side Did](#the-work-only-one-side-did) | landed | `-2.0%` |
| [The Step That Was Rederived Every Face](#the-step-that-was-rederived-every-face) | landed | `-70%` |
| [One Table That Wanted A Push, And Three That Did Not](#one-table-that-wanted-a-push-and-three-that-did-not) | landed | `-21%` |
| [Reading The Decode By File, Which Inlining Cannot Merge Away](#reading-the-decode-by-file-which-inlining-cannot-merge-away) | landed | `-49%` |
| [Both Sides Read By File, And The libc Row Retires](#both-sides-read-by-file-and-the-libc-row-retires) | retracted | `666,275 vs 855,430 instructions` |
| [The Mapping Loop That Derived A Corner It Was Already Holding](#the-mapping-loop-that-derived-a-corner-it-was-already-holding) | landed | `-3.4%` |
| [A Face's Degeneracy, Asked Once Instead Of Nine Times](#a-faces-degeneracy-asked-once-instead-of-nine-times) | landed | `-5.8%` |
| [The Vertex Map's Reach, Without The Branch](#the-vertex-maps-reach-without-the-branch) | landed | `-1.3%` |
| [The KD-Tree Encode, Counted For The First Time](#the-kd-tree-encode-counted-for-the-first-time) | landed | `-22.8%` |
| [Three Nulls From The Same Session](#three-nulls-from-the-same-session) | rejected | `+5.5%` |
| [The Corner Asked For Twice](#the-corner-asked-for-twice) | landed | `-1.5%` |
| [What The Clock Said About All Of It](#what-the-clock-said-about-all-of-it) | diagnostic | `-7.0%` |
| [The Decode's Turn: Five Calls The Inliner Was Pricing Wrong](#the-decodes-turn-five-calls-the-inliner-was-pricing-wrong) | landed | `-14.5%` |
| [One Tex-Coord Predictor, And An Exact Wrap Reconstruction -- Both Flat](#one-tex-coord-predictor-and-an-exact-wrap-reconstruction-both-flat) | null | `+0.064%` |
| [One Owner For The Parents, And Their Copies -- Encode Flat](#one-owner-for-the-parents-and-their-copies-encode-flat) | null | `+0.19%` |
| [The Encoder Binds By Version Too -- And Still Flat](#the-encoder-binds-by-version-too-and-still-flat) | null | `+0.58%` |
| [The Portable Parent, Made Structural -- And Measured Flat](#the-portable-parent-made-structural-and-measured-flat) | null | `-0.086%` |
| [The Small-Mesh Encode Cost, Reproduced Against Its Own Hypothesis](#the-small-mesh-encode-cost-reproduced-against-its-own-hypothesis) | retracted | `3.6%` |
| [The Per-Call Floor, Named In Full -- And Reuse Buys None Of It](#the-per-call-floor-named-in-full-and-reuse-buys-none-of-it) | diagnostic | `84 allocations` |
| [The Options Clone, Made -- As A Counted Change](#the-options-clone-made-as-a-counted-change) | landed | `84 -> 79 allocations` |
| [The Reuse Two Items Proposed, Which Was A Correctness Bug](#the-reuse-two-items-proposed-which-was-a-correctness-bug) | retracted | `0.72x` |
| [The Attribute Storage, Kept -- And It Pays](#the-attribute-storage-kept-and-it-pays) | landed | `4-5%` |
| [A Refresh, No Change Since The Attribute-Storage Round](#a-refresh-no-change-since-the-attribute-storage-round) | diagnostic | `<=0.03x` |
| [KTX2: Constant Tables, Built Per Decode](#ktx2-constant-tables-built-per-decode) | landed | `3.04x -> 1.27x` |
| [KTX2: Bit Reading, And Solid UASTC Blocks](#ktx2-bit-reading-and-solid-uastc-blocks) | landed | `1.27x -> 0.74x` |
| [KTX2: The BC7 Block Writer](#ktx2-the-bc7-block-writer) | landed | `1.02x -> 0.93x` |
| [KTX2: Zstd, And Which Decoder](#ktx2-zstd-and-which-decoder) | landed | `3.4 -> 2.5 ms` |
| [Point Clouds On One Thread: Zeros Nobody Read, And Reads In A Row](#point-clouds-on-one-thread-zeros-nobody-read-and-reads-in-a-row) | landed | `-21 to -34%` |
| [rANS Buckets For The Fine Slot Tables](#rans-buckets-for-the-fine-slot-tables) | landed | `-9 to -37% lidar decode` |
| [Two Attributes' rANS Runs In One Loop](#two-attributes-rans-runs-in-one-loop) | landed | `-16 to -19% splat decode` |
| [The Point Order Search, On One Thread](#the-point-order-search-on-one-thread) | landed | `-4.2 to -11.9% against the spatial order` |
| [Undoing A Difference As A Sum](#undoing-a-difference-as-a-sum) | landed | `-3 to -17% decode` |
| [Three Shorter Sums, All Null](#three-shorter-sums-all-null) | null | `-0.5 to +2%` |
| [The Encoder On Threads](#the-encoder-on-threads) | landed | `2.3x to 4.6x on 16 threads` |
| [The Decoder On Threads](#the-decoder-on-threads) | landed | `3.5x to 4.0x splat decode on 16 threads` |
| [The KD-Tree Walk On One Row](#the-kd-tree-walk-on-one-row) | landed | `33 MB -> linear, +0.7% to -9.6% time` |
| [Threads, Re-Measured For 2.3.0](#threads-re-measured-for-230) | diagnostic | `2.1x to 4.0x on 16 threads` |
| [glTF Primitives Side By Side](#gltf-primitives-side-by-side) | landed | `2.9x to 3.5x on 8 threads, 14x from validating once` |
| [WASM Decode Against Upstream's: An i128 Nobody Priced](#wasm-decode-against-upstreams-an-i128-nobody-priced) | landed | `-19 to -27% WASM decode` |
| [WASM Decode, Second Pass: The Position Table, And A Fairer Cold Start](#wasm-decode-second-pass-the-position-table-and-a-fairer-cold-start) | landed | `-10 to -14% WASM decode` |
| [The WASM Gap, Read Against Instruction Counts](#the-wasm-gap-read-against-instruction-counts) | diagnostic | `0.90x / 0.80x C++ instructions` |
| [The Same Lookups, On The Encoder And In The UV Predictor](#the-same-lookups-on-the-encoder-and-in-the-uv-predictor) | landed | `-6.5% encode, -6.3% UV decode` |
| [glTF Scenes Against three.js: Validation, JSON, Allocator](#gltf-scenes-against-threejs-validation-json-allocator) | landed | `64 -> 5.6 ms one-at-a-time reads` |
| [glTF JSON As A Flat Tape](#gltf-json-as-a-flat-tape) | landed | `1.86 -> 1.20 ms WASM open` |
| [A Faceless Mesh Encodes To Nothing](#a-faceless-mesh-encodes-to-nothing) | landed | `85 bytes -> the whole cloud` |
| [The Point-Cloud Heuristics, Re-Verified](#the-point-cloud-heuristics-re-verified) | null | `order search at the oracle; bucket rule stands` |
| [Lazy Subtrees, Priced Before Built](#lazy-subtrees-priced-before-built) | landed | `1.20 -> 1.10 ms WASM open` |
| [The Tape's Size, Taken Back](#the-tapes-size-taken-back) | landed | `147.2 -> 142.4 kB gzip` |
| [The glTF Reader Against Upstream's, By Size](#the-gltf-reader-against-upstreams-by-size) | landed | `142.4 -> 125.2 kB gzip` |
| [Writing glTF JSON After An Edit](#writing-gltf-json-after-an-edit) | landed | `0.34 -> 0.17 ms` |
| [draco-core's Optimization Level, Re-Measured On glTF Reads](#draco-cores-optimization-level-re-measured-on-gltf-reads) | diagnostic | `opt 2 stays: s is -13.3 kB for +7-18%` |
| [The KD-Tree Encoder On One Row](#the-kd-tree-encoder-on-one-row) | landed | `16.6 MB -> linear at d=255, -1.5% to -17.4% time` |
| [draco-core 2.3.1 Against 2.3.0](#draco-core-231-against-230) | diagnostic | `-27 to -35% WASM decode with predicted normals, -6 to -7% native` |
| [KTX2 In WASM: zrip, And The Transcoder's Optimization Level](#ktx2-in-wasm-zrip-and-the-transcoders-optimization-level) | landed (opt 2), deferred (zrip) | `zrip: 3x native, 1.9x WASM Zstd, 1.01x WASM decode; opt 2: 0.87x for +8.7 kB` |
| [`decode_draco` Against draco3d, And The Pool](#decode_draco-against-draco3d-and-the-pool) | diagnostic | `0.99-2.48x draco3d's speed; 8 streams 98 -> 42 ms on 4 workers` |
| [`createDracoLoader` Against DRACOLoader, In The Browser](#createdracoloader-against-dracoloader-in-the-browser) | diagnostic | `1.33-2.01x warm, 1.03-1.10x cold` |
| [Draco 1.5.7 vs 1.5.9 On The Same Rust Commit](#draco-157-vs-159-on-the-same-rust-commit) | diagnostic | `all output cells equal; Rust ahead in every 1.5.9 family and speed` |
| [KD-Tree Encode: Fused Axis Scan And `dim == 3` Partition](#kd-tree-encode-fused-axis-scan-and-dim--3-partition) | landed | `-7.6% to -13.3% dim=3 encode, -2.7% dim=6 cl=6, byte-identical` |
| [`compress_primitive` Per Call: What A Scene Pays Each Time](#compress_primitive-per-call-what-a-scene-pays-each-time) | landed | `1.3 ms of ~18 ms per call; document clone 6.1 ms + validation 2.2 ms remain` |
| [Point-Cloud POSITION Bounds Off The Packed Bytes](#point-cloud-position-bounds-off-the-packed-bytes) | landed | `bounds 4.8x; unquantized 200k-point encode -22%, quantized 0.5-7%` |
| [The Whole Suite Re-Taken After The Point-Cloud Rounds](#the-whole-suite-re-taken-after-the-point-cloud-rounds) | landed (pinning) | `no ratio moved; unpinned steps slowed ~1.5x partway, now pinned to one CPU` |
| [KTX2 UASTC To EAC: Slower Under rustc 1.100](#ktx2-uastc-to-eac-slower-under-rustc-1100) | diagnostic | `UASTC to EAC R11 +17%, RG11 +13%, same source` |
| [KTX2 UASTC To EAC: Sixteen-Bit Keys](#ktx2-uastc-to-eac-sixteen-bit-keys) | landed | `UASTC to EAC R11 -40%, RG11 -35%; UASTC 0.89x -> 0.79x of the reference` |
| [Varint Face Indices: A Layout Edge Two Calls Deep](#varint-face-indices-a-layout-edge-two-calls-deep) | landed | `-5.8% was layout (16 B, ~7% band); varint indices read in place -57%, layout-flat` |
| [Calls Left In Per-Element Loops: The Varint Case Was The Only One](#calls-left-in-per-element-loops-the-varint-case-was-the-only-one) | null | `parallelogram helper inlined 0%; bit encoders inlined +2 to +4.7% on kd-tree encode` |
| [Fixed Shifts for Varint Face Indices](#fixed-shifts-for-varint-face-indices) | landed | `strict width retained, 27-37% less time than c958c7b5` |
| [Writing Sequential Face Indices](#writing-sequential-face-indices) | landed | `11-18% less encode time on grids with varint indices` |
| [Traversal and KD-Tree Bit Streams](#traversal-and-kd-tree-bit-streams) | null | `small changes overlap the movement of unrelated controls` |
| [KD-Tree: Constant-Bit Skip, dim 3–6 Specialization, And IterMut Partition](#kd-tree-constant-bit-skip-dim-36-specialization-and-itermut-partition) | landed | `cl=6 dim=4–6 -25% to -50% encode, IterMut partition -5–8% dim=3, byte-identical` |
| [DirectBitEncoder u64 Buffer And KD-Tree Identity Attribute Packing](#directbitencoder-u64-buffer-and-kd-tree-identity-attribute-packing) | landed | `-29–33% DirectBitEncoder Ir, -781.3 KiB point_ids allocs at 200k points` |
| [DirectBitDecoder u64 Window And KD-Tree Unpacking](#directbitdecoder-u64-window-and-kd-tree-unpacking) | landed | `-4.7–12.0% KD-tree decode, 222.5M -> 214.4M Ir; RGB-D consumer benchmark -18.4% end-to-end vs 2.6.0` |
| [Reciprocal rABS Bit Write And Fixed FoldedBit32Encoder](#reciprocal-rabs-bit-write-and-fixed-foldedbit32encoder) | landed | `-1.0–5.6% KD-tree encode wall-clock time across dim 3..6, byte-identical` |
| [Direct KD-Tree Float32 Dequantization](#direct-kd-tree-float32-dequantization) | landed | `-2.3–7.2% KD-tree decode wall-clock time, 214.4M -> 206.3M Ir` |
| [Bulk DirectBitDecoder, Fixed FoldedBit32Decoder, And rANS Normalization](#bulk-directbitdecoder-fixed-foldedbit32decoder-and-rans-normalization) | landed | `-0.6–13.1% KD-tree decode, 206.3M -> 185.7M Ir` |
| [Direct KD-Tree Float32 Quantization And Dense Attribute Packing](#direct-kd-tree-float32-quantization-and-dense-attribute-packing) | landed | `-5.3–13.5% KD-tree encode wall-clock time, -39.23M Ir` |
| [Batched KD-Tree Leaf Bit Coding And Bulk DirectBitEncoder Write](#batched-kd-tree-leaf-bit-coding-and-bulk-directbitencoder-write) | landed | `-1.6–8.3% enc & -0.6–11.7% dec (+1.4% raw dim=5 outlier), -35.19M Ir` |
| [Const-Dimension KD-Tree Stack Walk](#const-dimension-kd-tree-stack-walk) | landed | `-3.5–12.1% KD-tree decode, -12.7% Ir (speed-0 enc +2.5–6.2% ms despite -2.4% Ir)` |
| [Hybrid cl=6 Single-Row Encode Dispatch](#hybrid-cl6-single-row-encode-dispatch) | rejected | `hybrid cl=6 loses inlining (+24.5M Ir vs 7e19d86f, +33.6M Ir vs d36613cf)` |
| [Inline cl=6 Axis Selection In Fixed KD-Tree Walk](#inline-cl6-axis-selection-in-fixed-kd-tree-walk) | landed | `cg-rgbd 0 -41.38M Ir (-11.2%, -13.4% vs 7e19d86f), raw cl=6 -2.8–5.1% ms` |
| [Fewer Per-Bit Branches In Binary rANS Bit Coders](#fewer-per-bit-branches-in-binary-rans-bit-coders) | landed | `decode -7.01M Ir (-5.6%), enc -0.17–0.24M simulated mispredicts; speed 5 enc -1.7–5.6% & dec -1.5–5.1%, speed 8 enc -2.1..+1.5%` |
| [Inline cl=6 Axis Selection In Fixed KD-Tree Decode](#inline-cl6-axis-selection-in-fixed-kd-tree-decode) | landed | `cl=6 dec -3.2–9.0% ms (-2.06M Ir), cl=5 dec -1.79M Ir (-1.5%)` |
| [Fuse CornerTable Vertex Corners Into Non-Manifold Pass](#fuse-cornertable-vertex-corners-into-non-manifold-pass) | landed | `Bunny enc -5.4–17.8% (-12.1% speed 5), -15.46M Ir (-9.6%)` |
| [Face-Wise EdgeBreaker Seam Detection And Encoding](#face-wise-edgebreaker-seam-detection-and-encoding) | landed | `cg-bunny-enc 5 -8.92M Ir (-6.1%), Bunny speed 5 enc -3.1%` |
| [Local 64-Bit Window In Tagged Symbol Decoding](#local-64-bit-window-in-tagged-symbol-decoding) | landed | `cg-bunny-dec -0.72M Ir (-3.4%); 32b-refill bitbuf rejected (+45.4k Bcm)` |
| [Adaptive Block Partition For KD-Tree Encoding](#adaptive-block-partition-for-kd-tree-encoding) | landed | `raw KD-tree -21.8–28.3%, RGBD -5.3–5.6%, xyz/pos+rgb neutral (+0.0–0.3%), lidar dim=4 speed 5/8 +0–0.7% (the `+1.3–1.5%` of the full matrix does not reproduce in isolation)` |
| [Hot-Path Rule Deduplication And 3-Component Dequantization](#hot-path-rule-deduplication-and-3-component-dequantization) | landed | `cg-rgbd-dec 5 -7.00M Ir (-6.07%); paired 4+4 dec -3.1–8.1% on xyz/lidar/rgbd, pos+rgb -0.4–2.7% (raw ctrl -1.3..+1.0%)` |
| [Bit-Coder Reserve Sizing And Seam Order Hoist](#bit-coder-reserve-sizing-and-seam-order-hoist) | landed | `RAnsBitEncoder entropy-sized scratch (System alloc, 10M zeros: 1.20 MiB -> 54.2 KiB) shared across FoldedBit32 streams (rgbd 200k enc -32 allocs / -76 KiB, peak unchanged), DirectBitDecoder::end_decoding frees buffer, seam corner order hoisted; Ir neutral (+0.00–0.06%)` |
| [Bitmask Block Partition, Direct Fixed Partition Call, And Branchless Half Delta](#bitmask-block-partition-direct-fixed-partition-call-and-branchless-half-delta) | landed | `cg-rgbd/xyz/rgb6 5 -6.9–7.9% Ir; paired 4+4 enc -2.0–4.4% on xyz/lidar5/pos+rgb and rgbd speed 8, rgbd speed 0/5 and lidar4 within ±0.8%; raw kdtree -1.2–5.0% (dec ctrl -0.8..+0.9%)` |
| [Branchless DirectBitEncoder::encode_bit And 64-Bit EdgeBreaker Symbol Window](#branchless-directbitencoderencode_bit-and-64-bit-edgebreaker-symbol-window) | landed | `branchless encode_bit: paired 4+4 enc -1.5–3.9% at speed 5 on every cloud, xyz -1.54% and pos+rgb -2.36% despite +0.35%/+0.83% Ir; 64b decode_symbol_stream -0.29–0.36% Ir; symmetric seam rejected (+3.96M Ir)` |
| [KD-Tree Node-Size Histogram, Single-Pass Mask/Bits Scan, And Rejected Partition Variants](#kd-tree-node-size-histogram-single-pass-maskbits-scan-and-rejected-partition-variants) | landed | `single-pass OR/AND + bit_length: -0.30–0.77M Ir on rgbd/rgb6 but +0.14M on xyz, one fewer 3.2–4.8 MB scan, Callgrind only; dim 7–8 encode ~1.9x dim 6 (generic walk); known_split, LARGE_NODE = 64 and 16..127 branchless partition rejected` |
| [MSB-First rANS Bit Encoder, 2-Way Lockstep FoldedBit32, And Precomputed KD-Tree Leaf Decode](#msb-first-rans-bit-encoder-2-way-lockstep-foldedbit32-and-precomputed-kd-tree-leaf-decode) | landed | `paired 4+4 enc -0.2–4.4% on every cloud and raw kdtree; dec -4.4–6.3% lidar4, -0.1–7.4% raw kdtree, but rgbd speed 8 +0.7/+1.7% (not investigated); cg-rgbd-dec -5.35M Ir (-4.93%), cg-rgb6 -4.73M Ir (-2.40%)` |
| [Single-Component KD-Tree Unpack And 12-Byte CornerTable SinkSlot](#single-component-kd-tree-unpack-and-12-byte-cornertable-sinkslot) | landed | `cg-rgbd-dec -3.50M Ir (-3.40%, Bi 200k→79), rgbd dec -2.8–4.4%; cg-bunny-enc -2.03M Ir (-1.50%), bunny speed 4/5/8 enc -2.5–4.5%; try_resize, 64-pt batch, and seen_small rejected` |
| [Measured Hot-Path Deduplication Sweep (Task 886)](#measured-hot-path-deduplication-sweep-task-886) | landed | `pack_mapped_points landed (-200k..-400k Ir, 0 dec delta, checked_mul on Int*); split_halves (+4.77M Ir dec), pick_best_axis_by/next_axis (+991k Ir / +2.3–3.7% dec), and AQT helper split (+2.4–4.4% fat-LTO layout) rejected` |
| [Alternating Batched Rounds In The Perf-Suite Harnesses](#alternating-batched-rounds-in-the-perf-suite-harnesses) | landed | `run-to-run p90 17.6/14.5% -> 13.1/12.5%, max 97/40% -> 39/50%; one whole-run C++ kd-tree decode slow mode (+30-55%) seen` |
| [Where A Mesh Decode Spends Its Time Against C++](#where-a-mesh-decode-spends-its-time-against-c) | diagnostic | `bunny decode vs gcc 1.5.9: Rust +13% Ir yet 1.25x faster at speed 0; speed 7 (1.07x) +19k branch misses all in the EdgeBreaker symbol pre-decode, +118k L1 misses in connectivity` |
| [Branchless EdgeBreaker Symbol Pre-Decode](#branchless-edgebreaker-symbol-pre-decode) | landed | `bunny speed 7 branch misses 100.2k -> 82.0k (C++ 81.4k), cycles -0.5..-2.5% per pair, valence control +-0.6%; byte-identical` |
| [Fusing The Corner-Table Check Into The Face Copy](#fusing-the-corner-table-check-into-the-face-copy) | null | `connectivity L1 gap is is_index_consistent (26k misses, ceiling ~1.4%), not doubled writes; fused copy loses vectorisation: +0.43..0.78M Ir, cycles 0..+2.5% / -4.8..+2.2%` |
| [Fixed-Dimension KD-Tree Walks For Dims 7 And 8](#fixed-dimension-kd-tree-walks-for-dims-7-and-8) | landed | `raw 200k-point tree, cl 5-6: encode -39..-41% cycles, decode -28..-30%; dims 4/6 controls within 1%; not on wasm32, where it cost +9 KB gzip` |
| [Binary rABS Refill Without A Branch](#binary-rabs-refill-without-a-branch) | landed | `rgbd decode s5 -5.4% / -3.6% (WSL / Windows), s0 -3.1% / -0.9%, s8 -0.7% / -1.0%; branch misses -23..-28%; mesh level on WSL, bunny s7 -4.4% on Windows; three fuller selects lost` |
| [Outline Cold rABS Refill And Register-Local LSB32 Decode](#outline-cold-rabs-refill-and-register-local-lsb32-decode) | landed | `rgbd decode s8 -2.79% cyc (-7.69% ins), s5 -2.90% cyc (-5.08% ins, -3.46% brmiss), s0 -1.73% cyc (-3.55% ins); Windows s8 -1.14%, s5 -0.93%, s0 -4.17%; 32-byte & 31 window rejected (+1.36% s8, +2.36% s5)` |
| [Two-Way Lockstep FoldedBit32Decoder](#two-way-lockstep-foldedbit32decoder) | rejected | `rgbd dec s5 +7.07% cyc (+12.97% brmiss), s0 +5.09% cyc (+9.33% brmiss); OoO already overlaps independent planes while odd-nbits/pair-loop branches hurt short KD-tree reads` |
| [L1-Chunked Vectorized Corner-Table Check And Face Copy](#l1-chunked-vectorized-corner-table-check-and-face-copy) | landed | `bunny s7 -0.36% cyc (-0.54% ins, -15.2k L1 misses/dec), bunny s0 -0.73% cyc (-0.28% ins, -13.7k L1 misses/dec); 4/4 pairs negative, rgbd controls flat` |
| [Branchless One-Byte Refill In Multi-Symbol rANS Runs](#branchless-one-byte-refill-in-multi-symbol-rans-runs) | landed | `bunny s7 -3.18% cyc / -3.29% Win (-36.01% brmiss), bunny s0 -0.68% cyc / -1.55% Win (-19.82% brmiss); 4-byte leading_zeros refill rejected (+0.15% / +2.34% cyc)` |
| [KD-Tree Specialization Alternatives (SoA, Generic Walk, Dropping Const Axis)](#kd-tree-specialization-alternatives-soa-generic-walk-dropping-const-axis) | landed | `dropping const AXIS in partition_fixed: cl=6 -4.1..-5.8% across dims 3-8, structured dim=8 -4.7%, drc-wasm -3.3 KB gzip; SoA +12..25% slower; GenericOpt +26..48% cl=6 / +10% cl=5 / +0.3..12% dec (-11.7 KB gzip)` |
| [KD-Tree Medium Block Partition (32–127) And Leaf Bit-Encoder Batching](#kd-tree-medium-block-partition-32127-and-leaf-bit-encoder-batching) | landed | `raw 200k random -5.9..-9.8% (structured -0.4..-1.1%), point_cloud_matrix 24/24 kd-tree cells faster (2.44/2.29/2.31x -> 2.51/2.40/2.38x vs C++ 1.5.9); drc-wasm +1.9 KB gzip (wasm-opt); BLOCK=64 and WalkSlice rejected` |
| [KD-Tree Small-Node U32 Bitmask Partition (12–31)](#kd-tree-small-node-u32-bitmask-partition-1231) | landed | `raw 200k random -3.7..-5.5% encode (structured -0.03..-0.05%), point_cloud_matrix kd-tree @0/5/8 75.7/64.3/63.7 -> 73.8/62.2/61.8 us/1k (2.58x/2.47x/2.45x vs C++ 1.5.9); drc-wasm +966 B gzip; ungated U32Mask, U32Gated8, U64Mask32, CountSplits2x rejected` |
| [Batched DirectBitDecoder Leaf Reads (total_bits > 32)](#batched-directbitdecoder-leaf-reads-total_bits--32) | landed | `raw 200k random dim=4..8 decode -3.2..-6.7%, point_cloud_matrix 200k pos+rgb (dim=6) decode 2-4% faster (6.47-8.88 ms vs 6.65-9.08 ms); drc-wasm -85 B gzip` |
| [Inline Folded Number Coding In KD-Tree Internal Walks](#inline-folded-number-coding-in-kd-tree-internal-walks) | landed | `raw 200k -1.0..-2.6% encode (structured -1.6..-3.1%), -2.6..-9.5% decode combined with batch_read; point_cloud_matrix kd-tree @0/5/8 decode 25.7/26.7/25.8 -> 24.0/24.5/25.5 us/1k (2.43x/2.65x/2.31x vs C++ 1.5.9); drc-wasm +582 B gzip; shallowest_axis_fixed null (-0.01..-0.59%)` |
| [One Window Helper For DirectBitDecoder Reads](#one-window-helper-for-directbitdecoder-reads) | rejected | `shared window_64 for peek_window_64 / decode_leaf_rotated_32 / DirectBitReadBatch::read_bits: decode +0.5..+1.3% instructions, +0.5..+2.3% cycles at dim 3/4/6 (dim 8 -3.3..-4.3% at +0.1% instructions); probe/direct-bit-window-helper` |
| [Constant-Axis Short-Circuit Via 8-Point Probe In best_axis_fixed](#constant-axis-short-circuit-via-8-point-probe-in-best_axis_fixed) | landed | `point_cloud_matrix kd-tree @0 73.3 -> 72.4 us/1k (2.58x -> 2.71x vs C++ 1.5.9; pos+rgb @0 2.88x–3.08x), volume pos+rgb @0 -6.8% isolated; drc-wasm +442 B gzip; full-scan branchy early exit rejected (+16% surface pos+rgb @0)` |
| [64-Bit Leaf Rotation Decode And ≤64-Bit Batched Leaf Encode](#64-bit-leaf-rotation-decode-and-64-bit-batched-leaf-encode) | landed | `point_cloud_matrix kd-tree @0/5/8 encode 2.83/2.57/2.51x, decode 2.48/2.68/2.37x vs C++ 1.5.9; pos+rgb decode -2.5..-7.7% isolated (volume pos+rgb @0 6.68 -> 6.16 ms), struct dim=8 dec -9.0%; drc-wasm +472 B gzip; shift-chain decode_leaf_rotated_64 rejected` |
| [KD-Tree Float Attribute Lookup](#kd-tree-float-attribute-lookup) | landed | 8192 scalar attributes, decode 8.67 to 1.23 ms |
| [KD-Tree Constant Runs](#kd-tree-constant-runs) | landed | 65536 one-bit XYZ points, decode -10 to -13% |
| [KD-Tree Full Row Unpacking](#kd-tree-full-row-unpacking) | landed | 65536 one-bit XYZ points, decode -29 to -36% |
| [Empty Folded Plane Pairs](#empty-folded-plane-pairs) | landed | one-point XYZ encode -55 to -59% |
| [KD-Tree Full Row Packing](#kd-tree-full-row-packing) | landed | 65536 one-bit XYZ points, encode -11 to -14% |
| [Windows Heap State In KD-Tree Timings](#windows-heap-state-in-kd-tree-timings) | diagnostic | 4096 one-bit XYZ points, encode +13 to +25% before heap warm-up and -35 to -38% after |
| [Reusing Packed KD-Tree Points](#reusing-packed-kd-tree-points) | landed | 4096 one-bit XYZ points, repeated encode -48 to -56% early and -3 to -6% with heap warm-up |
| [Bounded Corner Walks](#bounded-corner-walks) | landed | Bunny decode within 0.6% by median, 8192 tetrahedra +1.2 to +1.6% |
| [glTF Batch Compression Allocations](#gltf-batch-compression-allocations) | diagnostic | 32 shared triangles, one rollback clone and one DracoOnly compaction |
| [glTF Batch Peak Memory](#gltf-batch-peak-memory) | diagnostic | Peak and cumulative allocations across 34 scene and mode pairs |
| [The Grid Decode Harness, Alternated Too](#the-grid-decode-harness-alternated-too) | landed | 722-face grid at speed 0 `0.96-1.05x -> 1.21-1.30x`, harness only |
| [Real Models From One Source Stream](#real-models-from-one-source-stream) | landed | car encode at speed 1 `3.88x -> 1.90x`, bunny (drc) at speed 4 `1.54x -> 2.09x`, harness only |
| [Symbol Tables Over The Symbols That Occur](#symbol-tables-over-the-symbols-that-occur) | landed | 8 faces at 16 bits encode `0.36-0.40x -> 6.7-12x`, 244-face sphere decode `0.77-0.83x -> 2.3-3.1x`, same bytes |
| [What The Symbol Table Thresholds Rest On](#what-the-symbol-table-thresholds-rest-on) | landed | speed-10 encode at 16-18 bits, 722 to 12,082 faces: `0.75-0.87` of the time a binary search takes, in the cells that gain most, same bytes |
| [What The C++ Compiler Does To Speed 10](#what-the-c-compiler-does-to-speed-10) | diagnostic | synthetic encode `3.10x` with MSVC, `1.67x` with gcc on the same laptop |
| [Decode On Linux ARM](#decode-on-linux-arm) | landed | Neoverse-N2 against gcc 13, speed 5 `0.89x -> 0.99x`, speed 8 `0.95x -> 0.99x`; faster on x64 too, same output |
| [Starting Workers During Wasm Loading](#starting-workers-during-wasm-loading) | landed | 4.3 ms median paired saving after 500 ms of synchronous work |
| [Sequential Quantization Into Predictor Values](#sequential-quantization-into-predictor-values) | landed | sequential point-cloud encode takes `9-18%` less time at 1 to 56 attributes, same bytes |


## The 2026-08-17 Snapshot, Against The Patched Reference

**Superseded, and not comparable with anything else here.** The tables in this
section measure against the patched C++ checkout, so every C++ figure in them
carries the `4.8x` encode factor described in `PERFORMANCE.md`. They are kept
because several later rounds quote them as their starting point, not because
they describe either implementation.

Where the remaining gap was, measured rather than guessed, before the
corner-table access round documented below: a stage comparison against a
`RelWithDebInfo` build of the same upstream source put this port *ahead* on
entropy decoding (`0.25` ms against `0.53`) and on prediction (`0.20` against
`0.41`), and behind on two things -- the corner-table accessors with the
generic machinery around them (`2.4` ms against `0.38`), and memory traffic
(about `2` ms against `0.5`). The accessors were asked roughly twelve questions
per corner: `909,552` calls to `vertex` and `482,165` to `opposite` in one
69k-face decode. **These numbers predate the corner-table access round**
(accessor fusion, then the removal of a dead depth-first traversal that alone
accounted for `11-13%` of position-only decode time) and the call counts in
particular are now smaller by construction -- a fresh stage-by-stage profile
has not been re-run since, so treat this paragraph as history, not current
state, until it is.

The tables below are kept as they were measured, and are only meaningful
against the patched reference they name; replacing them needs a decision about
which C++ build is the reference, which is the maintainer's call.

Measured 2026-08-17 on the seeded and real-corpus profiles below, against the
C++ reference build, `3` runs each, every cell the median across runs of the
harness's own `avg [p10..p90]`. Absolute microsecond figures are comparable
only within a run and only against a snapshot taken the same way.

**How the process is started changes the C++ side by up to `45%`.** The same
binary, the same workload, `us/1k faces` on decode at speed `9`: `2,428` run
through `cargo test` from a bash shell, `2,101` through `cargo test` from
PowerShell, `1,671` launched directly. The Rust side reads `51.9`, `52.3` and
`52.3` across those three -- it does not move at all. Nothing about the code
explains this and the cause is not established; what it means in practice is
that a C++ figure carries its launch context with it, and comparing two
snapshots taken differently produces a difference that is entirely the
harness. This snapshot is therefore taken the way the commands in this
document are written -- `cargo test ... -- --nocapture` from a shell -- which
is also how the figures it replaces were taken.

Run-to-run agreement within one launch method is `1.2%` to `5.1%` on the
speedup column, so treat a difference under `5%` between snapshots as not
measured.

Seeded mesh sweep encode, `avg [p10..p90]` across `12` stratified samples:

Samples: `3` grid, `3` fan, `3` boundary ribbon, `3` torus.

Sampled points: avg `12,156`, p50 `9,664`, p10..p90 `[7,578..21,435]`.

Sampled faces: avg `18,641`, p50 `19,327`, p10..p90 `[15,151..21,487]`.

| Speed | C++ raw us | Rust raw us | C++ us/1k faces | Rust us/1k faces | Speedup |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | `30,027 [21,276..42,714]` | `9,822 [4,711..22,019]` | `1,591 [1,178..2,064]` | `545 [256..1,324]` | `4.25x [1.54..6.55]` |
| 1 | `29,292 [20,601..41,232]` | `9,526 [4,345..21,018]` | `1,549 [1,152..1,955]` | `527 [239..1,264]` | `4.23x [1.54..6.16]` |
| 2 | `25,418 [16,726..38,541]` | `7,311 [2,076..19,843]` | `1,346 [912..1,851]` | `410 [114..1,193]` | `6.58x [1.55..9.75]` |
| 3 | `25,162 [16,221..38,102]` | `7,274 [2,105..19,819]` | `1,331 [901..1,812]` | `408 [115..1,191]` | `6.56x [1.52..9.88]` |
| 4 | `25,238 [16,242..38,148]` | `7,250 [2,027..19,874]` | `1,336 [903..1,845]` | `407 [111..1,195]` | `6.65x [1.53..10.16]` |
| 5 | `24,789 [15,833..37,018]` | `6,975 [1,771..19,651]` | `1,313 [878..1,814]` | `392 [98..1,181]` | `7.33x [1.54..10.95]` |
| 6 | `24,933 [15,760..38,143]` | `6,978 [1,808..19,615]` | `1,318 [878..1,828]` | `392 [100..1,179]` | `7.30x [1.56..10.95]` |
| 7 | `24,991 [15,888..37,792]` | `6,964 [1,802..19,686]` | `1,323 [881..1,839]` | `392 [99..1,183]` | `7.38x [1.55..11.11]` |
| 8 | `24,678 [15,899..37,611]` | `6,866 [1,711..19,516]` | `1,307 [874..1,801]` | `387 [94..1,173]` | `7.57x [1.54..11.46]` |
| 9 | `24,635 [15,739..37,968]` | `6,861 [1,723..19,535]` | `1,303 [866..1,823]` | `386 [94..1,174]` | `7.65x [1.56..11.64]` |
| 10 | `779 [566..1,219]` | `625 [400..1,061]` | `41 [34..56]` | `32 [26..50]` | `1.30x [1.13..1.41]` |

Seeded mesh sweep decode, `avg [p10..p90]` across `12` stratified samples:

| Speed | C++ raw us | Rust raw us | C++ us/1k faces | Rust us/1k faces | Speedup |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | `47,083 [34,591..64,127]` | `1,625 [1,019..2,251]` | `2,492 [2,284..2,989]` | `85 [69..104]` | `29.65x [24.39..33.21]` |
| 1 | `46,634 [34,093..64,213]` | `1,528 [782..2,382]` | `2,466 [2,264..2,996]` | `79 [53..111]` | `33.03x [26.46..43.08]` |
| 2 | `46,553 [34,837..64,214]` | `1,293 [809..2,187]` | `2,463 [2,262..2,989]` | `67 [45..103]` | `39.15x [29.11..51.10]` |
| 3 | `46,226 [34,124..63,722]` | `1,218 [687..2,188]` | `2,443 [2,239..2,991]` | `62 [44..102]` | `42.12x [29.22..51.06]` |
| 4 | `46,276 [33,986..64,336]` | `1,235 [690..2,186]` | `2,446 [2,251..2,982]` | `63 [44..102]` | `42.04x [29.06..51.52]` |
| 5 | `46,284 [33,798..63,896]` | `1,108 [583..2,034]` | `2,447 [2,232..2,975]` | `57 [38..95]` | `47.57x [31.36..58.96]` |
| 6 | `46,193 [34,024..64,080]` | `1,104 [598..2,044]` | `2,445 [2,236..2,986]` | `56 [39..96]` | `47.41x [31.55..57.91]` |
| 7 | `46,124 [34,209..64,148]` | `1,110 [598..2,043]` | `2,439 [2,238..2,989]` | `57 [38..96]` | `47.51x [31.14..58.96]` |
| 8 | `46,074 [33,660..63,539]` | `1,022 [546..1,909]` | `2,436 [2,224..2,982]` | `52 [34..89]` | `52.31x [33.38..66.02]` |
| 9 | `45,940 [33,556..64,039]` | `1,023 [520..1,860]` | `2,428 [2,214..2,969]` | `52 [34..89]` | `52.43x [33.36..64.39]` |
| 10 | `296 [196..472]` | `223 [140..377]` | `16 [13..22]` | `12 [9..18]` | `1.37x [1.25..1.44]` |

Real `.drc` corpus normal-distribution sample:

Samples: `24` draws from `16` compatible real mesh fixtures, seed
`0x6a7573737265616c`.

Sampled points: avg `2,096`, p50 `97`, p10..p90 `[9..4,959]`, min..max
`[8..34,834]`.

Sampled faces: avg `4,001`, p50 `170`, p10..p90 `[9..8,525]`, min..max
`[8..69,451]`.

This sample is mostly small: half its meshes are under `170` faces, so it
measures per-call cost where the seeded sweep measures throughput.

Source `.drc` decode speedup: avg `14.71x`, p50 `13.02x`, p10..p90 `[4.22..25.11]`,
decoded size match `24/24`.

Real corpus re-encode/decode speedup:

| Speed | Encode avg | Encode p50 | Encode p10..p90 | Decode avg | Decode p50 | Decode p10..p90 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | `5.07x` | `5.19x` | `[3.13..6.39]` | `15.16x` | `13.97x` | `[8.90..23.42]` |
| 1 | `5.29x` | `5.19x` | `[3.22..7.25]` | `16.59x` | `16.08x` | `[8.97..27.31]` |
| 2 | `7.62x` | `7.69x` | `[3.61..10.93]` | `19.05x` | `17.49x` | `[9.24..31.64]` |
| 3 | `7.46x` | `7.65x` | `[3.43..10.53]` | `19.10x` | `17.74x` | `[9.15..32.22]` |
| 4 | `7.60x` | `7.66x` | `[3.98..9.86]` | `19.15x` | `17.85x` | `[9.30..31.00]` |
| 5 | `7.33x` | `7.80x` | `[3.58..9.61]` | `19.74x` | `18.33x` | `[10.24..32.74]` |
| 6 | `5.22x` | `5.49x` | `[2.80..7.00]` | `25.73x` | `29.83x` | `[8.73..41.89]` |
| 7 | `5.49x` | `5.71x` | `[2.99..7.25]` | `26.20x` | `30.49x` | `[9.55..42.59]` |
| 8 | `5.42x` | `5.76x` | `[3.11..7.45]` | `27.29x` | `32.22x` | `[9.72..45.06]` |
| 9 | `5.30x` | `5.71x` | `[3.04..7.52]` | `27.78x` | `33.62x` | `[9.49..44.90]` |
| 10 | `1.40x` | `1.44x` | `[1.03..1.88]` | `1.68x` | `1.56x` | `[1.42..2.13]` |

Every speed decodes the whole sample without failures, in all `3` runs. Speed
`0` once reported `3/24`, which was the separate-connectivity seam ordering
defect rather than a timing result.

## Rounds

In the order they were run, oldest first. Each names what it measured against;
where a round's C++ side is the patched checkout, its ratios are not comparable
with a pristine-build figure.

### Against The 2026-07-31 Figures

The figures this replaces read `3.49x` to `7.43x` on seeded encode and
`28.98x` to `49.76x` on decode. Taken the same way, today's are higher on
every speed of both, and the C++ side -- unchanged code, and the thing that
cannot have improved -- lands within `3%` to `8%` of what it read then, which
is what a session-to-session difference on one machine looks like:

| | C++ then | C++ now | Rust then | Rust now | Speedup then | Speedup now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| encode sp0 | `1,680` | `1,591` | `660` | `545` | `3.49x` | `4.25x` |
| encode sp9 | `1,410` | `1,303` | `438` | `386` | `7.43x` | `7.65x` |
| decode sp0 | `2,662` | `2,492` | `93` | `85` | `28.98x` | `29.65x` |
| decode sp9 | `2,644` | `2,428` | `59` | `52` | `49.76x` | `52.43x` |

Rust is `7%` to `18%` faster across the sweep and the C++ side moved `3%` to
`8%`, so the ratio rises everywhere: most on encode at speeds `0` and `1`
(`3.49x` to `4.25x`) and on decode at speed `10` (`1.19x` to `1.37x`), which
are the two places the optimization series paid the most. The real corpus
agrees -- encode `4.81-7.85x` to `5.07-7.62x`, decode `14.58-26.03x` to
`15.16-27.78x`, source `.drc` decode `13.76x` to `14.71x`.

An earlier version of this section reported the opposite, from snapshots taken
by launching the binary directly and compared against figures taken through
`cargo test`. That difference was the launch method described above, not the
machine and not the code, and it is the reason the method is now stated in the
first paragraph rather than left implicit.

### What The 2.0 Optimization Series Changed

The series between `7a277ff` and `f18f3e1` -- kd-tree walk, parallelogram
prediction bounds, corner-table construction, the entropy and normal memos --
measured as a paired A/B rather than against the snapshot above, since the
snapshot's own denominator moves. Both revisions were built with the same
toolchain and profile, and each binary carries its own copy of the unchanged
C++ side, which is the control: it agrees between the two to within `0.9%` on
the seeded sweep, so the Rust-side differences are the change.

These pairs were run by launching the binaries directly, which is the one
comparison the launch sensitivity above does not touch: it moves the C++ side
and leaves the Rust side alone, both revisions were launched the same way, and
what is being compared here is Rust against Rust.

Seeded sweep, `4` interleaved pairs, `us/1k faces` avg over the 12 samples.
The newer revision was faster in all `88` comparisons -- `4` pairs times `11`
speeds times encode and decode -- so the direction is not in question. Speeds
`3`, `4`, `6` and `7` track their neighbours and are left out of the table:

| Speed | Encode before | Encode after | Gain | Decode before | Decode after | Gain |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | `601` | `542` | `1.11x` | `86.8` | `84.2` | `1.03x` |
| 1 | `584` | `525` | `1.11x` | `81.2` | `78.3` | `1.04x` |
| 2 | `416` | `409` | `1.02x` | `68.8` | `65.8` | `1.05x` |
| 5 | `398` | `392` | `1.01x` | `59.5` | `56.7` | `1.05x` |
| 8 | `389` | `385` | `1.01x` | `55.5` | `51.8` | `1.07x` |
| 9 | `390` | `386` | `1.01x` | `55.3` | `51.9` | `1.07x` |
| 10 | `32.9` | `32.1` | `1.03x` | `13.8` | `11.5` | `1.20x` |

So on meshes of this size the series bought `1%` to `2%` on encode at speeds
`2` and above, `11%` at speeds `0` and `1`, and `3%` to `7%` on decode, with
`20%` at speed `10`.

The real corpus disagrees on encode. Over `5` interleaved pairs the newer
revision was faster in `11/55` encode comparisons against `41/55` decode ones:
encode is `3%` to `13%` slower across speeds `1` to `9` and unchanged at speed
`0`, while decode runs from `2%` slower to `5%` faster, most speeds landing
between `1%` and `3%` faster. Speeds `6` and `10` are left out of both ranges
because the C++ control moved `8%` between the two binaries' runs there, which
is larger than the effect being read.

The difference between the two profiles is mesh size, so the reading that fits
is per-call setup: a memo table earns its keep across thousands of faces and
is pure overhead on a mesh of eight, and half this corpus is under `170`
faces. That is a hypothesis this snapshot does not settle -- what it measures
is the sign and the size on both profiles, with the same control.

**It was taken further and it does not hold.** Measured payload by payload
against both revisions, the corpus figure is not a property of small meshes:
`3.6%` at eight faces at speed 5 and nothing resolvable anywhere else, with
the allocation counts identical across the series on every speed-5 cell. See
"The Small-Mesh Encode Cost, Reproduced Against Its Own Hypothesis" below --
including what an aggregate over a Gaussian sample of `17` files can do to a
per-payload effect.

### The 2026-08-18 Round, Including What Did Not Work

Measured on the Bunny, `2` seconds per run, `24`
to `40` interleaved runs per binary, and -- for anything claimed as a result --
two builds per condition, perturbed by a never-called function so their code
layout differs. That last part is not ceremony: on this workload two builds of
one condition sat `0.8%` apart, and a single-build reading of the encoder
change below said `2.6%` where the two-build reading says `1.9%`.

Landed:

- The corner table reserved once from the header's face count, capped by what
  the input could describe: `2.2%` at speed 1 with normals, `3.2%` on the
  position-only mesh at speed 5. A counting allocator found it -- ten
  reallocations totalling 3.9 MB to reach a 1.7 MB table.
- The sentinel test dropped from `CornerTable::vertex` and `opposite`, where
  the sentinel already indexes past the map: `2.3%` and `2.7%` on the
  position-only mesh.
- The traversal-order record reserved the same way as the corner table: `0.7%`
  on the position-only mesh, with both builds of each condition on the same
  median. Allocation per decode is now `98` calls and `7.8` MB, from `145` and
  `10.9` MB.
- The seed-free depth-first attribute traversal walked once per decode instead
  of once per attribute decoder, worth `8.7%` of decode at speed 5 and `3.7%`
  at speed 1 on a mesh with two attributes. A probe timed the walk at `1,153`
  ms of an `8,007` ms decode budget across two decoders before the change.
  Meshes with a single attribute decoder have no duplicate to remove and do not
  move.
- Parallelogram prediction in wrapping `i32` instead of widened `i64`, worth
  `0.65%` of decode at speed 5.
- The encoder's split-symbol lookup as a `Vec` indexed by face instead of a
  `HashMap` hashed by it, worth `1.9%` of encode.

Measured and rejected, so the next attempt can start elsewhere:

- Fetching the opposite face's three vertices in one bounds-checked slice
  rather than three accessor calls: `1.4%` **slower**.
- `#[inline]` on the ten hottest corner-table and mesh accessors, on the
  theory that they were not being inlined across codegen units: `0.2%` on
  decode and `0.5%` on encode, both inside the build-to-build spread. Retried
  on the position-only mesh, where those accessors are `17%` of self time
  rather than a diluted share: `0.35%`, still inside the spread. They are
  already inlined where it matters.
- Padding the corner maps with a trailing sentinel so `vertex` and `opposite`
  could clamp instead of checking: not implemented, because it does not pay.
  Clamping needs `min(index, len - 1)`, which is a comparison of its own, and
  the indexed load still carries a bounds check the compiler cannot elide
  without knowing the map is non-empty. What is left in those accessors after
  the sentinel test came out is one compare, one conditional move and one load
  -- about a cycle per call, which is what `get_unchecked` would also cost
  minus the compare.
- Rewriting `AnsDecoder::read_normalize` to pop from a prefix slice instead of
  indexing at an offset: not detectable.
- Skipping `CornerTable::is_index_consistent` entirely (a probe, not a
  proposal): not detectable, so the check is not what it costs. **Superseded,
  see "Round Three" below** -- that probe measured skipping the check on
  whichever payload diluted it enough to hide in noise; disassembling the
  function found it genuinely vectorized, and the actual redundant call (the
  main table scanned twice, not once) measures `1.8-2.1%` on the payload where
  it is not diluted.
- Reading the quantizer's three floats through one twelve-byte slice instead of
  twelve indexed byte loads: not detectable, so the compiler was already
  merging them.
- Reusing the `data_to_corner_map` that `assign_points_to_corners` already
  builds, instead of the attribute traversal building its own: the two are
  different walks, `34,834` entries against `35,924` on the Bunny, so there is
  nothing to reuse.
- Reserving the corner table's capacity up front from the symbol count instead
  of growing it a face at a time: `2.2%` **slower** as capacity-only and `2.5%`
  slower when the length was grown too. One large allocation takes its pages
  from the operating system, while incremental growth reuses pages the heap
  already holds -- and `14.7%` of this decode's time is already kernel-side
  page work, so adding to it is the wrong direction.
- Skipping the traversal cache's copy when a mesh has only one attribute
  decoder, on the theory that it copies three per-vertex vectors for nothing:
  `2.1%` and `2.2%` **slower** on a position-only Bunny, both builds agreeing.
  The cache is left copying unconditionally. The same pair of binaries also
  settles the question the cache raised: on that position-only mesh, where
  there is no second decoder to serve, the caching revision is `0.5%` to `0.6%`
  faster than the one before it, so nothing regressed for single-attribute
  meshes.
- Resolving the three corner vertices once in the valence traversal instead of
  through the per-delta helpers, which re-resolved `next` up to three times:
  not detectable. It removes real work and is not slower, but two builds per
  condition disagreed by `1.6%` and `2.1%` in the session that measured it, so
  it is not landed on evidence this weak.

What the profile says is left: on decode, roughly a fifth of self time sits in
the corner-table accessors and the generic machinery around them -- bounds
checks, `Option`, range iterators -- and `corner_table.rs` already records that
removing the bounds check there with `get_unchecked` is worth `2.0%`, which is
the standing price of the no-`unsafe` promise. Nothing else in either profile
is both this large and reachable without `unsafe` or a restructuring bigger
than a micro-optimization.

### The Corner-Table Access Refactor

Stage profiling against pristine upstream 1.5.7 attributed `59%` of the
decode-time gap to corner-table access -- `2.04` ms of self time on
`draco_core::corner_table` plus the generic bounds-check/`Option` machinery it
inlines into, against `1.19` ms for the equivalent work in C++. Per-call cost
had already been measured to a floor (`get_unchecked` worth `2.0%`, the
standing price of `#![forbid(unsafe_code)]`; the `%3` wrap branch and a
face-triple slice read both measured slower than what they replaced), so this
round targeted call *count* and structure instead: fusing compositions of
total accessors into one bounds-checked lookup, and removing one duplicated
traversal. Landing was gated on behavioural identity and no regression, not on
a speed threshold -- the goal was fewer places the access pattern lives, and a
speedup was a secondary question.

Measured with the same protocol as above, position-only Bunny at
speed 5 and the normal-carrying Bunny at speed 1, two builds per condition:

- `vertex_after`/`vertex_before` replacing the `vertex(next(c))` /
  `vertex(previous(c))` idiom at ~35 call sites (upstream's own long-standing
  TODO in `mesh_prediction_scheme_parallelogram_shared.h`), plus fusing
  `swing_left`/`swing_right`/`left_corner`/`right_corner` into one lookup each:
  within the `~1%` build-to-build spread on the position-only mesh, `4-5%`
  faster on the normal-carrying mesh at speed 1 (constrained multi-parallelogram,
  which walks these swings the most).
- `#[inline]` on the accessors, re-tested this time under a temporary
  `codegen-units = 16` bench profile (at the time the shipped
  `crates/Cargo.toml` had no `[profile.release]`, so a consumer's build got
  that instead of the `1` this harness normally pinned -- see "The Release
  Profile Nobody Had Set") to rule out the earlier null result being an artifact
  of the harness: still within the build-to-build spread. **Not applied a
  second time** -- the earlier rejection stands under the regime it was
  originally worried about not covering.
- Caching the previous fan step's `vertex()` answer per attribute table in the
  seam-detection walk (`assign_edgebreaker_points_to_corners`), replacing a
  short-circuiting `.any()` that re-asked a question the walk had already
  answered one step earlier: `0.4%` on the normal-carrying mesh, both builds
  agreeing to `0.04%`. No effect on position-only meshes, which walk no
  attribute tables.
- Unifying the two textually duplicated depth-first traversals (the generic
  mesh decoder's and EdgeBreaker's point-assignment copy) into one
  `corner_traversal::traverse_from_corner`, generic over an observer closure so
  monomorphisation still inlines it rather than a vtable call landing in the
  middle of a 200k-vertex walk: no measurable change on either payload, as
  expected -- the point was removing the duplicate, not speed.

Net: a few percent on the payloads that exercise the swing-heavy predictors,
nothing measurable on the plainest one, and one fewer place a future change to
traversal or fan-walking has to be made twice. The corner-table access layer
is now one lookup per composed question instead of a chain of total accessors
re-checking a sentinel each already answered.

What that moved on the Bunny table `PERFORMANCE.md` carries: against the
2026-08-18 figures it replaced, position-only went from `0.70x`/`0.69x` to
`0.78x`/`0.76x` at speeds 5 and 9, and the normal-carrying mesh from
`0.97x`/`0.86x` to `1.01x`/`0.93x` at the same speeds -- consistent with the
`11-13%` and `2.7-2.9%` the two payloads showed in this round's interleaved
A/B, which is a different tool measuring the same change and landing on the
same number twice.

### Round Two: A Traversal Nobody Read

A call-count comparison against pristine C++ (instrumenting every `CornerTable`
method, one cold decode each side, counts are exact rather than sampled) found
that despite the round above, Rust still made `25%` more table loads per
corner than C++ -- and, unlike per-call cost, that gap was concentrated: the
`opposite`-family calls were `49%` over C++'s count, `left_most_corner` was
`2.0x` over. That is a call-count anomaly, not a per-call one, so it called for
reading code next to its C++ counterpart rather than another accessor
micro-benchmark.

`MeshEdgebreakerDecoder::assign_points_to_corners` ran a full depth-first
traversal -- `is_vertex_on_boundary`/`swing_*` on every vertex -- to fill
`point_ids` and `data_to_corner_map`. Grepping every read of both arrays found
none: the function's actual output, `mesh.set_face`, already built every face
straight from `corner_table.vertex`/`vertex_after`/`vertex_before`, and
`data_to_corner_map`'s one external consumer (`take_data_to_corner_map`) wrote
it to a field nothing ever read again. C++'s own source for the equivalent
function confirms the shortcut is exact, not an approximation: when there are
no attribute seams, `AssignPointsToCorners` skips the traversal entirely and
reads vertex indices straight off the corner table, verbatim the same
operation Rust's dead-code path was gated behind an unused DFS to reach. This
also retracts an earlier explanation in this document's history: the
"mesh assembly" profiling bucket that showed `0.23` ms in Rust against `0.00`
in C++ was attributed at the time to profiler inlining hiding C++'s work
elsewhere. It was not an attribution artifact -- it was this traversal, doing
real, measurable, entirely unread work.

A smaller instance of the same shape sat one function up: `vertex_to_corner_map`
was built with a per-vertex `left_most_corner()` call, on a table just
truncated to exactly that length -- so every call was answering a question a
direct transform of the vec already in hand could answer without a bounds
check.

Deleting the dead traversal and simplifying the vec build (two builds per
condition): `11-13%` faster on the position-only Bunny at
speeds `5` and `9`, `2.7-2.9%` faster on the normal-carrying Bunny at speed
`1` -- all several times the `~1%` build-to-build spread. A `decode_loop` run
confirms the mechanism rather than just the direction: `137` to `129`
allocations per decode, `13.18` to `12.80` MB, matching the four `Vec`s
(`point_ids`, `data_to_corner_map`, `visited_vertices`, `visited_faces`) the
deleted traversal no longer allocates.

The lesson for the next round: the accessor-fusion work above was aimed at
per-call cost, which was already close to its floor, so it found a few
percent. This found over ten, and it was sitting in plain sight the whole
time -- a traversal whose output had no reader was never going to show up in
an accessor-level profile as anything other than "more calls", and the fix was
proven safe by reading two call graphs side by side, not by guessing and
measuring.

### Round Three: The Same Table, Checked Twice

A call-count instrumentation pass confirmed round two's arithmetic exactly:
table loads on the position-only Bunny went from `1,403,540` to `1,125,237`
against a pristine-C++ count of `1,125,393` -- parity to `156` loads, and
`left_most_corner` matched C++'s `72,869` to the call. The load-count lever is
now fully spent; nothing more is reachable that way.

A fresh samply profile of the resulting build (position-only, speed 5) found
`Ord::max` and `wrapping_add` sitting at `3.49%` and `2.01%` of self time --
line-table attribution pointed at `is_index_consistent`'s branchless-max fold.
Disassembling it settled whether that was a scalar bug before spending a
single benchmark run on it: it is not -- SSE2, 8 `u32` per iteration, a
sign-flip trick that keeps the max reduction branch-free. The cost is
bandwidth, not instructions: the fold streams the full `1.67` MB
corner-to-vertex and opposite-corner arrays, and `MeshEdgebreakerDecoder::
assign_points_to_corners` and `MeshDecoder`'s attribute-traversal generators
each ran it once on the exact same, by-then-unmodified table -- one check
doing the other's job over again. C++ carries no equivalent check on this path
at all.

Landed: an `already_validated` flag threaded through the shared DFS helper so
the main-table callers skip the second scan while the seam-broken clone (a
different table, checked nowhere else) keeps its own. `1.8-2.1%` on
position-only at speeds 5 and 9, `1.0-1.2%` at speed 0 (the prediction-degree
traversal, a second call site with the same shape), no detectable change on
the normal-carrying mesh at speed 1 where the same absolute saving is a
smaller share of a larger decode. This also resolves a standing contradiction:
an earlier round's probe recorded skipping the check entirely as "not
detectable" -- that was true on whatever payload diluted a `2%`-ish saving
below the noise floor, not evidence the check was free.

**Resolved by disassembly.** `next_in_face`'s `4.26%` self time is real work,
not an attribution artifact, and not a bug. Extracting the `.o` from the
`codegen-units = 1` build and listing its symbol table found no standalone
symbol for `next_in_face`, `prev_in_face`, or any of `vertex`, `opposite`,
`next`, `previous`, `vertex_after`, `vertex_before`, `swing_left`,
`swing_right`, `left_corner`, `right_corner`, `face`, `first_corner`, or
`left_most_corner` -- every one of them is inlined at every call site, crate
wide, with no exception. Samply's `4.26%` is the sum of dozens of inlined
copies of the same six-instruction wrap (`lea`/`imul 0xaaaaaaab`/`cmp`/branch,
matching the standard unsigned-`%3` magic multiply) correctly attributed back
to one source line by the compiler's debug info, not one hot function paying
call overhead. One instance, read straight out of the disassembly of
`assign_points_to_corners`'s inlined tail loop:

```
1c3c: lea  rax, [rdi + 2*rdi]                  ; c0 = f * 3
1c56: mov  edx, [corner_to_vertex_map + 4*c0]  ; vertex(c0) -- plain load
1ca2: lea  r8d, [eax + 1]                      ; next_in_face: c+1, then
1ca6: imul ecx, r8d, 0xaaaaaaab                ;   the %3 test, then the
1cb5: add  eax, -2                             ;   c-2 branch -> vertex_after
1cbf: imul ecx, eax, 0xaaaaaaab                ; prev_in_face on the same c0,
1ccd: dec  eax                                 ;   mirrored              -> vertex_before
```

Both C++'s `Next`/`Previous` and Rust's `next_in_face`/`prev_in_face` run the
identical `%3` test the identical number of times for the identical
compositions (`SwingLeft`/`SwingRight`/`Vertex(Next(c))` and their Rust
mirrors) -- and round three's call-count instrumentation already put the two
sides at load parity to `156` calls out of `1.1` million. So this is not extra
work Rust does that C++ skips, the way the dead traversal and the doubled
consistency scan were; it is the same work both sides do, made visible here
only because this build's debug info resolves it down to source lines. There
is nothing to fix -- the arithmetic-vs-branch form was already decided (branch
wins by `8.8%`), and the only way to do less of it is fewer swing/vertex_after
compositions, which is exactly what the load-count parity says is not
available anymore.

### Round Four: The Allocator, Not The Bytes

The fresh profile that closed round three's open question also surfaced a
bucket nobody had attributed yet: `memset` (`5.07%`), three separate
`Vec::push_mut` leaves (`3.51%` combined), `ptr::write` (`3.41%`), and
`intrinsics::unlikely` (`2.49%`) -- roughly `14%` of self time with no single
source line to point at. `SAMPLE_ALLOC=1` on `decode_loop` (already built for
exactly this) gave the concrete shape instead of a guess: one position-only
decode makes 27 allocations at or above 64 KB, and one size --
`139,336` bytes, `num_vertices * 4` -- accounts for **twelve** of them. Some
are genuinely necessary, separate buffers (`vertex_to_data_map` in the
attribute-traversal generator, two `Vec<CornerIndex>::resize` calls inside
`SequentialIntegerAttributeDecoder::decode_values`, `vertex_to_corner_map`'s
own build); at least one is a leftover of round two's own fusion, which
replaced a per-vertex `left_most_corner()` loop with `.collect()` and removed
the function calls but not the allocation. A separate three-step growth
(`65,536` -> `131,072` -> `262,144` bytes) showed an unreserved
`Vec<PointIndex>` inside `EdgebreakerConnectivityDecoder::decode_connectivity`
paying for its own capacity doubling mid-decode.

Before restructuring any of that, the cheaper question: is this bucket
allocator overhead or data-volume bandwidth? Swapping the global allocator to
`mimalloc` (dev-only, `#[global_allocator]` in the harness binaries, never in
the library -- allocator choice is the consumer's call, same as PGO) answers
it without touching a line of `draco-core`. Two builds per condition:

| payload | speed | system allocator | mimalloc | win |
| --- | ---: | ---: | ---: | ---: |
| position only | 1 | `6,530` | `5,067` | `22.4%` |
| position only | 5 | `4,191` | `2,946` | `29.7%` |
| position only | 9 | `3,691` | `2,576` | `30.2%` |
| with normals | 1 | `12,333` | `9,919` | `19.6%` |
| with normals | 5 | `7,282` | `5,395` | `25.9%` |
| with normals | 9 | `4,579` | `3,332` | `27.2%` |

(microseconds per decode, median of two builds each side.) Every row's
build-to-build spread was under `0.3%`; these wins are `60`-`100x` that.
Correctness checked directly, not assumed: both binaries decode to the
identical `34,834`-point, `69,451`-face mesh from the identical `58,893`-byte
stream.

This is by a wide margin the largest single lever this session found -- bigger
than the dead traversal, the doubled consistency scan, and the accessor fusion
combined. And it answers its own question: the bucket was allocator overhead,
not bytes touched, since nothing about the *data volume* changed, only which
code manages the heap.

Re-run through `decode_loop` itself (not the separate harness, so C++ and
Rust+mimalloc come from one tool, one build of each, one payload load) against
pristine 1.5.7:

| payload | speed | C++ | Rust (mimalloc) | ratio |
| --- | ---: | ---: | ---: | ---: |
| position only | 1 | `6,688` | `5,536` | `1.21x` |
| position only | 5 | `3,596` | `3,243` | `1.11x` |
| position only | 9 | `3,096` | `2,677` | `1.16x` |
| with normals | 1 | `14,338` | `11,046` | `1.30x` |
| with normals | 5 | `8,174` | `5,738` | `1.42x` |
| with normals | 9 | `4,486` | `3,464` | `1.30x` |

Every row is now Rust ahead, several by a wide margin -- a reversal from the
system-allocator table above (worst case `0.76x`, position only speed 9)
without a single line of `draco-core` changing. The library itself cannot make
this choice for its consumer, so it stays out of the `[Speed Snapshot]`
headline numbers above until this document's maintainer decides whether and
how to recommend it downstream (a `README` note, a Cargo feature on a
consuming binary, nothing at all). But for anyone choosing an allocator for a
binary that links this crate, the number to know is `20-30%` on decode alone.

What is still unmeasured: this session did not verify what allocator the C++
reference itself effectively uses (plain MSVC `operator new`/Windows heap, by
everything read of its build so far) -- if it is the same default heap Rust
was fighting, the fair comparison for *both* sides swapping allocators remains
open, and the `1.1x`-`1.4x` numbers above should be read as "Rust with a
better allocator against C++ with the default one," not as a claim about
which language's default is faster in general.

### Source-Level Follow-Up: Audited, Not A Win

The twelve `139,336`-byte sites and the unreserved connectivity-decode `Vec`
looked like a natural next step once mimalloc named the shape of the problem
(call count, not bytes moved) -- reduce the count at the source instead of
paying it faster. Two lines of follow-up, both closed without a fix:

**The growing `Vec`.** `SAMPLE_ALLOC=1` traced three reallocations
(`65,536` -> `131,072` -> `262,144` bytes) inside
`EdgebreakerConnectivityDecoder::decode_connectivity`'s call tree, debug-info
labelled `RawVec<PointIndex>`. Every `.push()` reachable from that function --
including through the `EdgebreakerTraversalDecoder` trait methods -- was
checked directly: `active_corner_stack` capacity `16`, `invalid_vertices`
capacity `2,048`, `processed_connectivity_corners` capacity `69,451` (exactly
its `reserve()`, no overshoot). None match. A crate-wide grep for
`Vec<PointIndex>` outside encode-only files turns up nothing reachable from
decode at all -- the label really was a debug-info artifact of LLVM folding
identical-layout generic instances (`PointIndex`, `VertexIndex`, `CornerIndex`
and bare `u32` are all 4-byte Copy newtypes with identical codegen). Both
guesses about *which* field the folded name stood in for were wrong, though --
resolved in round five below by a debugger, not by more reading.

**The twelve `139,336`-byte sites.** Traced as far as backtraces allow: one is
round two's `vertex_to_corner_map` build in
`MeshEdgebreakerDecoder::decode_connectivity`; two are `Vec<CornerIndex>::resize`
inside `SequentialIntegerAttributeDecoder::decode_values`, sized for the
parallelogram predictor's own `data_to_corner_map`; the largest identified
group -- three of the twelve -- are `point_ids`, `data_to_corner_map`, and
`vertex_to_data_map` inside `generate_point_ids_and_corners_dfs_for_table`.
Reading that function settles the question a lifetime audit exists to answer:
all three are written in the same closure on every iteration of the same
traversal, live simultaneously, and are returned to the caller as
`AttributeTraversalArrays` -- cached and read again by every later attribute
decoder. Nothing here is scratch space with a lifetime that ends before the
next allocation starts; every buffer found is a real, load-bearing, distinct
output, not a duplicate of work already done (the shape that made the dead
traversal and the doubled consistency scan free to delete). A shared
scratch-buffer pool does not apply. The only route left to fewer allocations
here is a structural one -- folding the three parallel `Vec`s into one `Vec`
of a small struct, cutting three allocations to one at the cost of touching
`AttributeTraversalArrays`'s definition and every destructuring call site --
which is a real refactor with its own correctness surface, not a quick
follow-up to a benchmark. Left undone: the allocator question is answered and
cheap; this one is neither, so it stays optional rather than becoming the next
step by default.

### Round Five: The Table Nobody Reserved

Source reading and static disassembly closed round four's growing-`Vec`
question as far as they could and left it unresolved. A debugger picked up
where they stopped. `cdbX64.exe` (the classic console engine bundled with
WinDbg Preview; `kernelbase!HeapReAlloc` never resolved in this environment --
no route to the public symbol server -- so the breakpoint went on the
crate-generated `__rust_realloc` shim directly, found by wildcard symbol
search once `.sympath+` pointed at the harness's own build directory)
conditioned on the exact byte size (`0x40000` = `262,144`) and read the call
stack past the one-time encode `decode_loop` also runs before its timed
decode loop -- the first hits at that exact size were
`MeshEdgebreakerEncoder::encode_connectivity`, not decode at all, and cost a
round of confusion before the harness's own `encoded: ...` line printing
between hits made the boundary obvious. The hit that mattered landed inside
`EdgebreakerConnectivityDecoder::decode_connectivity`, confirming the
attribution round four already had, and disassembling the caller found the
real field: offset `self+0x30`, three `Vec`s in from the start of
`CornerTable` -- `vertex_corners`. `VertexIndex`, `CornerIndex` and
`PointIndex` are all 4-byte Copy newtypes with identical codegen, so LLVM had
folded `vertex_corners: Vec<CornerIndex>`'s `RawVec` instantiation into
`PointIndex`'s; the debug-info label was accurate about *a* type, just not
about which field carried it.

`vertex_corners` grows through `set_left_most_corner`'s `resize`, one vertex
at a time, called from five different symbol arms across the whole
connectivity decode -- the one table of `CornerTable`'s three that
`try_reserve_faces` never touched, because it is indexed by vertex rather than
by face or corner, and nothing had sized it against the vertex count already
being tracked for exactly this purpose
(`EdgebreakerConnectivityDecoder::max_num_vertices`). Landed as
`try_reserve_vertices`, mirroring `try_reserve_faces` down to why it is
capacity-only, reserved against `max_num_vertices.min(input_face_bound)` --
not `max_num_vertices` alone, which traces back to a header count checked only
against `3 * num_faces`, not against the stream size; `input_face_bound` is
what already keeps that count from being honoured past what the buffer could
describe, for the other two tables, and this reuses that guarantee rather than
placing new trust in an unvalidated count.

Two builds per condition: `3.0-3.4%` on position-only
at speed 5, `1.2-1.4%` at speed 9, `1.8-1.9%` on the normal-carrying mesh at
speed 1 -- several times the `0.0-0.4%` build-to-build spread on these runs.
`decode_loop`'s own count: `91` to `77` allocations per decode, `7.39` to
`7.02` MB -- a drop in count and bytes together, the signature of removing a
reallocation chain rather than changing what gets computed. This is the first
fix this session found by disassembling a specific live allocation rather than
by reading source or a static disassembly first; both had already been tried
on this exact question and both stopped short of the field.

### Round Six: A Corner Nobody Wanted

A fresh profile after round five showed the same shape as before it -- the
same accessor and entropy machinery at the top, nothing newly hot -- on the
position-only Bunny, which this session had already spent five rounds on. The
`SAMPLE_ALLOC` histogram was similarly quiet: no more repeated-size families
past the twelve already audited and closed. Profiling a payload nobody had
looked at yet this round -- the normal-carrying Bunny at speed 1, which
exercises the geometric-normal predictor and constrained multi-parallelogram
that position-only never touches -- surfaced `CornerPositions::get` at four
separate source lines, `~3.6%` combined.

Reading it found the same shape as `vertex_after`/`vertex_before` were built
to fix, one level up: `compute_predicted_value`'s fan walk computed a
neighbour corner with `next`/`previous` for no reason but to hand it to `get`,
which immediately turned it back into a vertex to key its cache.
`vertex_after`/`vertex_before` already fold that round trip into one lookup;
the fan walk just wasn't using them, because the cache's key was a vertex and
`get`'s parameter was a corner. `get` now delegates to a new
`get_by_vertex`, and the fan walk calls that directly, checked to answer the
same `[0, 0, 0]` for an invalid vertex that the old corner-checked early
return did -- not by adding an equivalent check, but because
`position_for_vertex`'s own bounds check already lands there by construction.

`2.5%` on the normal-carrying Bunny at speed 1, two builds per condition, no
detectable change at speeds 5 or 9 (`0.0-0.4%`, inside the build-to-build
spread) -- a different normal-prediction mode there runs this loop less. The
lesson for the next round: the two most recent finds came from switching what
gets profiled, not from digging deeper into the same payload after its easy
answers ran out.

### A Source-Level Follow-Up, Audited -- Not A Win

The same normal-carrying profile put `compute_original_values` at three
source lines, `~2-3%` combined, in the constrained multi-parallelogram
predictor -- the scheme speeds `0` and `1` use. Reading it found a genuine
redundancy: the pass that decides which of a vertex's fan corners qualify as
parallelograms already asks the corner table and `vertex_to_data_map` for a
corner's opposite and that opposite's three neighbour vertices' data ids, to
check the qualifying condition -- then keeps only the corner index. The
second pass, for every corner that qualified, asked the exact same four
questions again to get the exact same three answers. Neither table changes
between the passes, so the second answer is provably identical to the first,
not just usually so. Carrying the three already-resolved data ids alongside
the corner removes the second pass's redundant calls entirely, along with an
`Option`-unwrapping triple and its error closure that existed for a failure
which -- given the first pass already succeeded on the same lookup -- could
not occur.

Landed anyway, but not for a measured win: speeds 0
and 1, two builds per condition, found `0.0-0.4%`, inside the build-to-build
spread. Re-reading which lines the profile actually named explains why: `1066`
and `1070` are the *qualifying* pass's own lookups, run once per swing step
across the whole fan; `1206` is the tail's averaging division. None of the
three are the redundant second pass this fix removes, which only runs for the
up-to-four corners that qualify per entry -- evidently too small a volume to
clear noise, unlike the profile line count made it look. The fix stands on its
own terms regardless: `cargo test`'s byte-exact corpus is unchanged, the
removed code was provably dead work, not a guess that didn't pay off, and this
session's standing rule is architecture and correctness first -- a clean
simplification that measures to zero is not a reason to keep the redundant
version.

### The Same Fusion, Two More Predictors

Grepping the rest of `prediction_scheme_*` for `corner_table.next`/`.previous`
found the geometric-normal predictor's shape twice more: both texture-
coordinate predictors' `compute_predicted_value` (the current portable one and
the pre-2.2-bitstream legacy one) computed a neighbour corner for no reason but
to hand it to `vertex` -- checked in both, same as before, that the corner had
no other use in the function. Fixed on the decode side of both;
`legacy_bitstream_decode` is a default feature, so the deprecated file's fix
runs under the same `cargo test` as everything else. The encode side of each
carries the identical shape and is left alone, matching every other case of
this fusion this session.

No tracked asset carries texture coordinates at Bunny scale, so measuring
needed a synthetic UV-carrying variant built from the normal-carrying mesh.
Two builds per condition: no detectable change at
speeds 1 and 5, ambiguous at speed 9 where the two baseline builds disagreed
with each other by more than the apparent head/base gap. The geometric-normal
fix's `2.5%` came from a call inside a fan walk, repeated once per neighbour
across every step; this call runs once per data entry with no loop to
compound it in, the same shape that made the constrained-multi-parallelogram
fix two commits back measure to zero. Landed for the same reason that one
was: correct, provably equivalent, `cargo test` unchanged.

### The Same Bug, A Smaller Table

The redirect back to memory allocation -- the session's own earlier finding
that the dominant remaining gap was allocator-shaped, not per-call accessor
cost -- prompted a grep for every other `.resize()` call across the crate,
looking for more of round five's shape: a `Vec` grown one element at a time
with no upfront reservation. `EdgebreakerConnectivityDecoder::is_vert_hole`
matched exactly: `mark_vert_not_hole` grows it via `resize(index + 1, true)`,
called from five symbol arms during connectivity decode, same as
`vertex_corners` before round five's fix, and for the same reason -- nothing
had sized it against `max_num_vertices`, already tracked for exactly this
purpose. Reserved the same way, against `max_num_vertices.min(input_face_bound)`.

`decode_loop`'s allocation count: `77` to `65` allocations per decode, `7.02`
to `6.95` MB -- the same drop-in-count-and-bytes signature as round five,
confirming a reallocation chain was removed rather than the amount of work
changing. Two builds per condition, position-only at
speeds 5 and 9 and the normal-carrying mesh at speed 1: no change past the
build-to-build spread at any of the three. `is_vert_hole` is `Vec<bool>`,
one byte per vertex against `vertex_corners`' four, so the reallocation
chain it was making moved far fewer bytes -- round five's win was mostly
about what was being copied, not how many times. Landed for the fix itself,
matching this session's standing rule that a correct, provable simplification
lands even where it doesn't clear the noise floor.

Two other `.resize()` call sites share the identical shape --
`vertex_valences` in `mesh_edgebreaker_traversal_predictive_decoder.rs` and
`mesh_edgebreaker_traversal_valence_decoder.rs` -- but belong to the
predictive and valence traversal decoder types, not the Standard type any
benchmark payload in this session's corpus exercises. Left open rather than
fixed blind.

### The Traversal Nobody Thought Was The Default

The previous round's "not the Standard type any benchmark exercises" was
wrong. `select_edgebreaker_traversal` picks the valence traversal for any
mesh with 1000+ faces below speed 5 -- exactly what this session's own
speed-1 measurements have been decoding through since round one, on every
Bunny variant. `vertex_valences` in both `mesh_edgebreaker_traversal_valence_decoder.rs`
and its type-1 legacy sibling `mesh_edgebreaker_traversal_predictive_decoder.rs`
grow one vertex at a time from `on_vertex_created`, the same shape as
`vertex_corners` and `is_vert_hole` before them -- deliberately left unsized
against the bitstream's own vertex count, since that count is an unvalidated
header claim.

Fixed with a new trait method rather than another one-off: `EdgebreakerTraversalDecoder::reserve_vertices`,
a sibling to the existing `reserve_traversal_order`, called once from
`decode_connectivity` with the same already-validated bound the corner table
and `is_vert_hole` already trust
(`max_num_vertices.min(input_face_bound)`) -- honouring it costs nothing a
hostile stream could not already cost through normal decode. A decoder with
no such table inherits the trait's no-op default.

`decode_loop`'s allocation count at speed 1: `105` to `91` allocations per
decode, `7.61` to `7.25` MB -- the same signature as the two fixes before it.
Two builds per condition, speed 1: `~0.5-0.8%` on
`bunny_pos` and the normal-carrying Bunny, both past the `~0.4%`
build-to-build spread; no change past the spread on the UV variant. The
type-1 predictive decoder has no benchmark payload -- it is reachable only
under `force_predictive_traversal`, a pre-0.10.0 compatibility path -- so it
is fixed on the strength of being the identical shape as its valence
sibling, unmeasured; `cargo test`'s legacy round-trip fixtures cover it for
correctness, not speed.

### The Encoder's Turn: Dead State And Unreserved Symbols

Every allocation round so far had audited decode; the encoder -- the side the
synthetic sweep puts at `0.90x` of C++ at speeds 5-9 -- had never had the same
treatment. A new `encode_loop` example (the encode-side sibling of
`decode_loop`: one side per process, counting allocator, `SAMPLE_ALLOC`
backtraces) gave the encoder its first allocation histogram, and it held the
same shapes decode's five rounds had already named:

- `encoded_faces`, a `Vec<(FaceIndex, CornerIndex)>` pushed once per face and
  read by nothing -- the decoder's dead-traversal shape again, paying a
  65 KB -> 1 MB reallocation chain per encode. Deleted.
- The per-symbol vectors (`symbols`, `symbol_to_encoder_corner`,
  `processed_connectivity_corners`) growing unreserved through capacity
  doubling. Upstream reserves `processed_connectivity_corners_` against
  `num_faces` (`mesh_edgebreaker_encoder_impl.cc`); all three are now
  reserved the same way.
- `generate_attribute_traversal`'s `corner_order` collected to exact capacity
  and then pushed the init-face corners past it, doubling a 278 KB buffer to
  add a handful of entries. Sized for both parts up front.

Two source-reading finds against upstream `ComputeOppositeCorners` landed in
the same commit: the half-edge removal shifted the whole remaining bucket
with `copy_within` (a `memmove` call per matched half-edge, ~100k per Bunny
encode) where C++ shifts one entry at a time and stops at the first unused
slot -- now the same early-stopping loop; and the degenerated-face count ran
as a separate whole-table pass after `compute_vertex_corners`, where C++
counts it inside the half-edge loop against the pre-split vertex map -- now
counted there, which also pins the count to the same table state C++ reads
(the late pass could in principle disagree after non-manifold vertex
splitting).

`encode_loop` on the position-only Bunny at speed 5: `163` to `101`
allocations per encode, `17.2` to `12.5` MB, output byte-identical
(`58,893` bytes; `83,754` at speed 9, also matching the C++ bridge's output
exactly). Two builds per condition:

| payload | speed | encode |
| --- | ---: | ---: |
| position only | 5 | `6.1-6.5%` |
| position only | 9 | `4.2-4.9%` |
| position only | 1 | `1.9-2.5%` |
| with normals | 5 | `3.6-4.3%` |

Decode as the control: the `real_bench` pair read the head `3-5%` slower on
decode, which none of the changed functions can reach (`CornerTable::init`
and everything under it is encoder-only). Cross-checked in a different
binary: `decode_loop` built at both commits shows mixed-sign differences
under `1%` and identical allocation counts (`65` allocations, `6.95` MB both
sides), so the `real_bench` decode delta is that binary's link layout, not a
regression -- and a reminder that the harness-side `black_box` pad perturbs
the harness binary's own code, not the layout of the `draco_core` rlib it
links, so two "independent" builds of one condition share more layout than
the protocol assumes.

Against the standing `0.90x` encode gap at speeds 5-9, this round closes
roughly half to two-thirds of it on the payloads measured. What the fresh
profile says is left on encode: the corner-table complex (`~23%` self time,
the same half-edge search C++ runs), `geometry_indices::eq` inside those
linear searches, and the generic bounds-check/`Option` machinery -- the same
floor decode reached, with the same `2.0%`-with-`unsafe` standing price. The
kd-tree encoder's six-copies-per-node pattern (the decode side's `edaba23`)
remains open and unmeasured; nothing here benchmarks a kd-tree encode.

### What The Encoder Actually Spends Its Time On

The round above left "the corner-table complex, `~23%` self time" as the
encoder's remaining lead, read off a whole-encode profile. That reading was
wrong by a factor of two, and finding out changed what the next round should
be.

`log2` looked like the obvious next target -- `8.3%` self time at speed 1 on
the normal-carrying Bunny, with `shannon_entropy` another `7.0%` beside it.
It is not a target at all: upstream computes `frequency * log2(frequency)`
for the old and new frequency of every symbol on every peek, with no memo,
and this port has memoised it since `f9a331d`. On that axis the port is ahead
of C++ by construction, and the remaining calls are the cost model itself,
which byte parity pins. A new caller-attribution pass (which call sites put
time in a hot leaf, as opposed to the profile resolver's "where does time go")
settled that in one command instead of a benchmark round.

The real shape came from a harness the tooling did not have: one that loops
`CornerTable::init` alone. **Corner-table construction is `5.4`
ms of an `11.4` ms position-only speed-5 encode -- about `45%`.** The
whole-encode profile had attributed `10%` to `CornerTable::init`, because
inlining splits the function across source lines and an inclusive-by-name
rollup counts only the frames that survive as symbols. One source line's
inclusive share is not a stage's cost, and this document had been reading it
as one.

Two changes went in on the strength of that, both provably identical and
neither a speedup:

- `init` filled `corner_to_vertex_map` with a bounds-checked store per corner
  over a `resize` fill that every one of those stores overwrote. Corner
  `3f + i` is face `f`'s vertex `i`, so the map is the face array read as one
  flat run -- `clear` plus `extend_from_slice`, one copy, no fill.
- `compute_opposite_corners` indexed `vertex_edges` per entry while searching
  a vertex's half-edge bucket and again while inserting into it, re-reading
  `vertex_offset` inside the search loop. A vertex's half-edges are one
  contiguous run, so both now slice that run once and iterate it.

Measured on the changed path rather than through the encode that dilutes it:
two builds per condition, 14 interleaved rounds each, `5373.5` to `5375.9`
us/init -- **`+0.05%`**, with the two head builds straddling the two base
builds. Real work came off and no time did. That is the third independent
bounds-check null in this codebase (the rANS LUT elisions cost `+0.7%` and
`+1.4%`, the face-triple slice read `1.4%` slower), and the reason is the one
the earlier nulls also had: a predicted bounds check off the dependency path
is absorbed by an out-of-order core. Treat the class as unpaid here until a
profile says otherwise.

The same session also corrects the previous round's control reading. A
`black_box`-guarded pad in `real_bench.rs` perturbs the *harness* binary's
layout and leaves the `draco-core` rlib's alone, which is why two "builds per
condition" agreed to `0.1-0.4%` there. Putting the pad inside `draco-core`
instead puts the floor at `~1.4%` on this workload -- an order of magnitude
larger, and the floor a library change actually has to clear. Every figure in
the previous round is well above `1.4%` and stands; the point is that the
floor quoted beside them was measured on the wrong binary.

### The Biggest Stage Is Not The Gap

That left the question worth asking: `45%` of encode is one algorithm C++ runs
too, at per-corner costs already measured to their floor -- is the port behind
*there*? Nothing had ever compared the stage on its own, because the bridge
exposed no corner-table entry point and a whole-encode benchmark times this
stage together with everything around it.

Added: `draco_profile_corner_table` in the bridge, and a
`corner_table_loop` example that runs both sides on the identical flat face
array, each building it once outside its own timed loop. It prints the vertex
and degenerated-face counts from both so a run that built two different tables
is visible rather than quietly comparable.

Stanford Bunny, `69,451` faces, position only, against the pristine 1.5.7
`Release` build pinned explicitly through `DRACO_CPP_BUILD_DIR` -- three runs
of `120` iterations each:

| side | us per build |
| --- | ---: |
| C++ `CornerTable::Create` | `6,462` / `6,555` / `6,805` |
| Rust `CornerTable::init` | `5,390` / `5,393` / `5,453` |

Both sides build the same table (`34,834` vertices, `0` degenerated faces).
**The port is `1.2x` ahead on the stage that is `45%` of its encode**, and the
gap is a fifth of the measurement, far above anything a floor could explain.
The unpinned run -- which had picked up the other locally available optimized
build -- gave the same answer, so the direction is not an artifact of which
reference was linked.

That is a redirect, not a result to celebrate. If the port is ahead on `45%`
of encode and still behind overall at speeds 5-9, then the entire remaining
gap lives in the other `55%` -- the traversal, the predictors, the entropy
stage -- and every round that has gone into the corner-table complex has been
spending effort on the half that was already winning. The next round should
start by splitting *that* half the same way this one split the table: a
per-stage comparison against C++ on identical input, before any profile gets
read for hot lines.

The caveat on this number, stated so it is not read as more than it is: it
compares one function against one function on a manifold mesh with no
degenerate faces and no attribute seams. It says nothing about how the two
sides behave on the inputs where their non-manifold handling diverges.

### The Sweep For What The Lint Cannot See

`encoded_faces` was the second write-only structure found by hand (the
decoder's dead traversal was the first), which raised the right question:
why does nothing catch these? Because nothing can -- rustc's `dead_code`
lint counts a write as a use (`.push()` is a method call on the field), so
state that is written and never read is outside its reach by construction,
and in a profile a dead write is indistinguishable from a live one. The only
detector is grepping for readers.

So that grep ran as a sweep: every struct field in `draco-core` with writes
and no reads anywhere in the crate. Three candidates; one
(`attribute_predictions`) was a false positive, read across a line break the
single-line pattern missed. The two real ones are gone: `point_to_vertex_map`
on `MeshEncoder`, which on the sequential path allocated an identity
`(0..num_points).collect()` -- `139` KB on the Bunny -- solely to fill a field
nothing read; and `init_face_input_indices`, whose own comment said "for our
own debugging". Output byte-identical, no speed claim made or needed. The
sweep is cheap to re-run and worth re-running after any porting burst, since
ported-but-unread state is exactly what a behaviour-first port produces.

### And The Whole Encode, Against A Reference Pinned On Purpose

Pinning `DRACO_CPP_BUILD_DIR` for the stage comparison also made the
denominator cheap to take, and it does not say what this document's headline
says. `encode_loop`, Bunny, position only, `40` iterations a side, timed
region matched, pristine 1.5.7:

| Speed | C++ | Rust | | bytes |
| ---: | ---: | ---: | ---: | ---: |
| 1 | `32,843` | `23,807` | `1.38x` | `45,135` |
| 5 | `12,621` | `11,259` | `1.12x` | `58,893` |
| 9 | `11,961` | `11,369` | `1.05x` | `83,754` |

Both sides emit byte-identical payloads at every speed, which is what makes
the comparison a comparison. **On this asset the encoder is ahead at all three
speeds**, where the `[Speed Snapshot]` table above -- taken on the synthetic
seeded sweep -- reads `0.90x` at speeds 5 and 9.

Decode, taken the same way in the same session as a check on the pinning
rather than as news, reproduces the Bunny table above: `5,777` / `3,279` /
`2,950` us for C++ against `6,575` / `4,252` / `3,785` for Rust at speeds
`1` / `5` / `9` -- `0.88x`, `0.77x`, `0.78x`, against the `0.86x`, `0.78x`,
`0.76x` already recorded there. So the decode figures were taken against a
pristine reference and stand as written; it is the *bridge* tables, and the
encode half of the warning above, that needed correcting.

Both encode readings are real; they are different assets, and the split is the
same one decode already showed, where the synthetic sweep said `1.6x` behind
and the Bunny said `1.3x` at worst. The synthetic position-only meshes are roughly `19k` faces
against the Bunny's `69k` and cost about twice as much per face on both sides,
so they weight per-call setup far more heavily. Neither table should be quoted
as "the" encode ratio without naming its asset; this session's work makes the
Bunny row move and leaves the question of which asset a consumer resembles
exactly where it was.

### Splitting The Other Half, And Where The Sweep's Gap Actually Was

The previous round ended by saying the remaining encode gap must live outside
the corner table, and that the next step was to split that half the same way.
Doing it moved the question twice before it produced an answer.

**First: the harness was comparing unequal regions.** `draco_profile_encode`
builds its `draco::Mesh` under a separate timer and times `EncodeMeshToBuffer`
alone; `encode_loop`'s Rust side timed `set_mesh(mesh.clone())` together with
the encode. Every figure it had produced compared a Rust encode plus a 1.2 MB
mesh copy against a C++ encode without one. Charged separately, the clone is
`~160` us on the Bunny and speed 5 reads `10,590` us where the mixed region
read `11,259` -- so the Bunny table above understates the port by about `6%`.

**Second: the gap is not spread across the sweep, it is one family.** The
sweep's twelve meshes are four families, and its aggregate `0.90x` hid the
fact that three of them were already ahead. Dumped to `.obj` (via
`dump_seeded_meshes_as_obj`) and run through the pinned tools at speed 5,
before this round's fix:

| family | C++ | Rust | |
| --- | ---: | ---: | ---: |
| grid | `2,638` | `2,077` | `1.27x` |
| torus | `2,630` | `2,279` | `1.15x` |
| fan | `17,631` | `16,242` | `1.09x` |
| **boundary ribbon** | `3,152` | `3,516` | **`0.90x`** |

All three ribbon seeds were behind (`0.90x`, `0.96x`, `0.85x`); nothing else
was. So "the encoder is `10%` behind at speeds 5-9" was never a property of
the encoder -- it was one topology, averaged into a sweep.

(The deficit itself did not survive a better harness: see [One Run For The
Whole Matrix](#one-run-for-the-whole-matrix), where the ribbon interleaved in
a single process reads `0.98-1.04x` rather than `0.90x`. What this round found
inside it -- three passes over the positions where one does -- was measured
against paired Rust builds and stands on its own.)

**Third: splitting the ribbon.** `corner_table_loop` puts its table at C++
`1,031` against Rust `794` -- `1.30x` ahead, the same direction as the Bunny.
Subtracting leaves everything-else at C++ `2,121` against Rust `2,722`, so the
whole `364` us deficit and more sat outside the table, exactly where the last
round predicted.

**What was there.** Attributing every sample to its nearest `draco_core`
caller rather than reading a self-time table found `position_bounds` at
`10.9%` of the ribbon encode and `5.6%` of the Bunny's -- larger, on the
ribbon, than the entire gap. `build_encoded_mesh_info` runs unconditionally on
every encode, and on the quantized position path it built the portable
attribute, built the dequantized attribute from that, and folded the result,
to report six numbers. `EncodeMeshToBuffer` does none of this, so part of the
"gap" was work the two sides were never both doing.

The fix is not to skip the reporting but to stop paying three passes for it:
the quantize/dequantize round trip is monotonic non-decreasing per component,
so the extremes map to the extremes and folding the *original* attribute then
round-tripping two scalars is the same answer. One pass, six scalar
operations, no attributes materialized.
`quantization_round_trip_monotonic_test` pins the monotonicity itself, and
fails when the round trip is deliberately broken.

Two builds per condition perturbed inside
`draco-core`, 24 interleaved rounds: **`12.2-12.8%` on the ribbon, `6.0-6.4%`
on the Bunny**, paired builds agreeing to `0.6%`. Against C++ at speed 5,
medians of three rounds, the ribbon family goes from `0.85-0.96x` to
`0.98-0.99x` -- parity, within the C++ side's own `10%` run-to-run drift on
this payload, against the Rust side's `1.7%`.

Method notes worth carrying, both of which cost time this round:

- **Quote the C++ side as a median of several runs, or not at all.** On the
  ribbon it moved `3,236` to `3,632` between runs of one binary on one
  payload -- `10%`, enough on its own to invent or erase a gap this size. The
  Rust side held to `1.7%` across the same runs.
- **A sweep's average is not a workload.** Four families were averaged into
  one ratio that described none of them, and the round that chased it spent
  its effort on the corner table, which was ahead on every family. Split a
  composite benchmark before optimizing against it.

After this, the port is ahead or at parity on every seeded family and every
Bunny speed measured. The open leads it leaves are listed under
[Unexplored](#unexplored), of which the `fan` family is by far the largest:
splitting it the same way found `15,679` us of its `16,465` us encode inside
`CornerTable::init` -- `95%`, against `802-818` us for the ribbon and grid
tables at comparable face counts.

### The Fan's Quadratic Stage Was Not The One Predicted

The previous round handed this one the largest measured lead in the encoder:
`15,679` us of the fan family's `16,465` us encode inside `CornerTable::init`,
`19x` per face what the same table costs on a grid, with the hypothesis that
`compute_opposite_corners` searches a high-valence vertex's half-edge bucket
linearly and is therefore `O(valence^2)` on the hub.

**The hypothesis was wrong, and the counter that killed it is the cheapest
thing in this round.** A valence histogram confirmed the shape of the input --
the bipyramid fan has two hub vertices of valence `8,401` against a median of
`4`, where grid and ribbon peak at `6` and `3`. But counting the actual trip
counts of the bucket search, the insertion scan and the removal shift found
all three linear, and the fan doing *fewer* search steps than the grid at
comparable face count:

| family | faces | max valence | search steps | insert | shift | `init` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | `18,050` | `6` | `72,294` | `45,220` | `44,839` | `938` |
| ribbon | `19,458` | `3` | `87,560` | `48,646` | `29,185` | `1,022` |
| fan | `16,802` | `8,401` | `67,207` | `33,603` | `33,603` | `24,866` |

`compute_opposite_corners` searches the *sink* vertex's bucket, and on a fan
the sink of a hub-incident corner is a ring vertex of valence four. The hub's
own bucket is written, not searched.

**Timing the three stages of `init` separately put `18,847` us of the fan's
`19,827` in `break_non_manifold_edges`** -- `95%` of the build, against
`237-355` us for the same stage on grid and ribbon. That function walks the
1-ring around each pivot and, for every edge, scans the list of edges already
seen around that pivot looking for a repeated sink vertex. The list is the
pivot's valence, so the walk is `O(valence^2)` -- on the hub, `8,401^2` per
hub, twice.

**The fix is an index over that list, and it needs only two entries per key.**
The scan takes the first entry whose corner differs from `opp_edge_corner`,
skipping the one that merely closes the 1-ring; the corners stored are
distinct, one per corner visited around the pivot, so at most the first
candidate can ever be the skipped one. A per-sink-vertex slot holding the
first two corners answers the scan in `O(1)`, and a generation stamp scopes
the table to one pivot walk without clearing it.

Rust matches upstream here line for line, including the asymmetry where the
pushed key is `vertex(Previous(current_c))` while the lookup key is
`vertex(Next(current_c))`. That oddity is preserved -- the index is keyed on
what is stored, not on what the comment says is stored.

`corner_table_loop`, pinned 1.5.7, 100 iterations:

| family | C++ table | Rust table before | Rust table after |
| --- | ---: | ---: | ---: |
| grid | `1,082` | `818` | `926` |
| ribbon | `1,059` | `802` | `925` |
| **fan** | `16,968` | `15,679` | **`886`** |

Whole encode at speed 5, `encode_loop`, three interleaved rounds per side,
medians:

| seed | C++ | Rust before | Rust after | |
| --- | ---: | ---: | ---: | ---: |
| fan 0 | `18,340` | `16,242` | `1,783` | `10.3x` |
| fan 1 | `23,776` | -- | `2,070` | `11.5x` |
| fan 2 | `14,838` | -- | `1,588` | `9.3x` |

Grid, ribbon and torus were run in the same session as controls and did not
move: `2,050`, `3,370` and `2,290` us against C++ `2,330`, `3,240` and
`2,690`.

So the fan family goes from `1.09x` to `9-11x` ahead, and the cost that made
it the largest lead in the document is gone from the Rust side while C++ still
pays it in full. This is the first place the port beats the reference by an
order of magnitude, and it does so because upstream's `TODO(ostava)` on this
loop was never taken up.

**`break_non_manifold_edges_matches_the_list_form`** pins the change: random
triangle soups over four to eight vertices produce the folded 1-rings the
function exists for, and every one is built twice -- once through the index,
once through upstream's list scan kept as `break_non_manifold_edges_by_list`
-- with the two `opposite_corners` arrays compared. The test asserts that the
breaking path fired on more than a hundred of the thousand soups, so it cannot
pass by never exercising what it covers, and disabling the index's lookup
makes it fail.

One thing the test does *not* cover: across those thousand soups the list form
never once skipped a match and then took a later one, so the second-slot
fallback is unexercised. It is kept because it is what upstream's loop does,
not because a case for it was found.

Method note: **a hypothesis with arithmetic behind it is still a hypothesis.**
The `O(valence^2)` reasoning was right about the shape of the cost and wrong
about which loop paid it, and the twenty-line counter that settled it ran
before any code was changed. Stage timings inside a function that is already
known to be the hot one cost almost nothing and would have pointed straight at
the answer.

### The Restart Upstream's TODO Points At, Tried And Rejected

`break_non_manifold_edges` has a second quadratic shape, and it is the one
upstream marked: `TODO(ostava): This can be optimized as we don't really need
to iterate over all corners.` Breaking an edge sets `mesh_connectivity_updated`
and the whole corner sweep runs again from zero. The bound is real -- a sweep
that updates connectivity does at least one break, breaks are bounded by
edges, so the worst case is `O(corners * edges)`.

**The bound is not the behaviour.** A sweep does not stop at the first break;
it continues, breaking everything it meets, and only the corners a broken walk
left unvisited need another sweep. Counting sweeps over 140 random triangle
soups -- 50 to 7,000 faces over 4 to 60 vertices, the densest folding this
document has been able to construct -- the count saturates at **three**, and
does not grow with size:

| soups | sweeps |
| ---: | ---: |
| 6 | `1` |
| 16 | `2` |
| 58 | `3` |

A clean manifold mesh does one sweep, so the restart costs nothing at all
there. Two deliberately constructed shapes -- a cluster of folded 1-rings
placed ahead of a large clean grid, and a 200,000-face soup -- both did one
sweep and never triggered it.

The optimization was written anyway: corners never become unvisited, so a
repeated sweep can start at a cursor advanced past the visited prefix instead
of at zero. It is four lines, preserves the visit order exactly, and it was
**not kept**. What it saves is bounded by construction at two linear scans of a
`bool` array over `num_corners` -- about `0.3%` of a table build on the only
inputs where it happens at all -- and the A/B says so: `34,064` to `36,361` us
on the worst soup, `5,120` to `4,408` on another, which is a change reading as
noise in both directions. The function's subtlety is what made the previous
round misdiagnose it; adding state to it for an effect below the measurement
floor is the wrong trade.

Worth carrying: **a complexity bound and a measured trip count are different
claims.** This loop's worst case is quadratic and its observed cost is a
constant three sweeps, and only one of those two facts tells you whether to
spend code on it.

### One Run For The Whole Matrix

Every per-family figure above cost a process per cell: `encode_loop` takes one
mesh, one side and one speed, so a four-family table at five speeds is forty
processes, the two sides never see the same machine conditions, and the rounds
needed to beat the C++ side's drift multiply all of it. `encode_matrix` runs
the matrix in one process, interleaving the sides within each round, and
prints the median with **the spread beside it** -- a cell whose spread is wider
than the gap it claims resolved nothing, and that should be visible rather
than assumed.

Five rounds, 80 iterations per cell, pinned 1.5.7:

| payload | speed | C++ | spread | Rust | spread | |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | 0 | `6,138` | `11.3%` | `3,997` | `9.4%` | `1.54x` |
| grid | 3 | `2,240` | `12.9%` | `1,692` | `3.5%` | `1.32x` |
| grid | 5 | `1,935` | `2.9%` | `1,446` | `2.6%` | `1.34x` |
| grid | 8 | `1,802` | `2.8%` | `1,358` | `2.3%` | `1.33x` |
| grid | 10 | `584` | `3.4%` | `379` | `3.8%` | `1.54x` |
| ribbon | 0 | `7,142` | `2.8%` | `5,084` | `7.3%` | `1.40x` |
| ribbon | 3 | `2,863` | `7.4%` | `2,913` | `7.4%` | `0.98x` |
| ribbon | 5 | `2,652` | `2.5%` | `2,577` | `2.0%` | `1.03x` |
| ribbon | 8 | `2,510` | `2.5%` | `2,411` | `2.0%` | `1.04x` |
| ribbon | 10 | `1,082` | `1.0%` | `824` | `3.7%` | `1.31x` |
| torus | 0 | `7,165` | `1.9%` | `4,737` | `1.2%` | `1.51x` |
| torus | 3 | `2,750` | `3.8%` | `2,073` | `3.8%` | `1.33x` |
| torus | 5 | `2,260` | `3.7%` | `1,752` | `3.0%` | `1.29x` |
| torus | 8 | `2,096` | `4.9%` | `1,626` | `3.4%` | `1.29x` |
| torus | 10 | `593` | `3.4%` | `398` | `6.2%` | `1.49x` |
| fan | 0 | `21,248` | `2.8%` | `3,421` | `1.6%` | `6.21x` |
| fan | 3 | `18,067` | `6.1%` | `1,523` | `3.3%` | `11.86x` |
| fan | 5 | `17,810` | `5.4%` | `1,299` | `2.9%` | `13.71x` |
| fan | 8 | `17,957` | `3.9%` | `1,232` | `1.9%` | `14.58x` |
| fan | 10 | `583` | `2.7%` | `366` | `1.3%` | `1.59x` |

Every cell's two output sizes matched, which the harness checks and flags, so
this is a correctness sweep as well as a timing one.

What it changes:

- **The ribbon was never behind.** The per-process runs put it at `0.90-0.96x`
  and this document has carried that as the one family the port had not won.
  Interleaved in one process it is `0.98x` to `1.04x` at speeds 3-8 and
  `1.31-1.40x` at the ends, with the only sub-parity cell carrying a `7.4%`
  spread on both sides -- unresolved, not lost. What the earlier figure
  measured was two processes, not two encoders.
- **Speed 10 is a different encoder.** It drops both sides by roughly `25x` on
  every family and puts the fan back at `1.59x`: the sequential encoder builds
  no corner table, so the topology that dominates every other speed does not
  exist there. Any figure quoted as "the encoder" that averages speed 10 with
  the rest is averaging two different programs.
- **Speed 0 is the widest margin on the manifold families** -- `1.40-1.54x`,
  against `1.29-1.34x` in the middle -- and it is the only speed range this
  document had never split per family.
- **The absolute numbers are lower than the per-process ones** (grid speed 5
  reads `1,446` here against `2,050` there), on both sides by a similar
  factor. Ratios within one harness are comparable; absolute figures across
  the two are not, and the tables above were taken with the older one.

### The Diagnostic Pass, Run Once For Everything

Four of the open encode leads needed a number before they could be ordered,
and run separately each would have cost its own sweep. `encode_matrix` gained
three opt-in emitters instead -- `STAGES`, `ALLOC`, `SAMPLE_ALLOC` -- and
`draco-core` an off-by-default `count_table_loads` feature, so one run answers
all of them. Installing the counting allocator did not move the timings: grid
speed 5 reads `1,447` us against `1,446` in the run before it.

**`CornerTable::init` is no longer one stage's problem.** Medians over 80
builds per payload:

| payload | total | opposite_corners | break_non_manifold | vertex_corners |
| --- | ---: | ---: | ---: | ---: |
| grid | `648` | `144` `22%` | `318` `49%` | `187` `29%` |
| ribbon | `565` | `154` `27%` | `245` `43%` | `165` `29%` |
| torus | `821` | `174` `21%` | `360` `44%` | `287` `35%` |
| fan | `621` | `131` `21%` | `302` `49%` | `188` `30%` |

`break_non_manifold_edges` is `43-49%` of the build on **every** family,
including three that have no non-manifold edge at all. On those it walks every
corner's 1-ring, twice -- once swinging left to the boundary, once swinging
right recording sink vertices -- and concludes nothing. That walk is the same
one `compute_vertex_corners` makes immediately afterwards. Nothing has been
tried here yet; it is the largest thing this pass found.

**The ribbon allocates 19,541 times per encode.** Allocations per encode, from
the same run:

| payload | speed 0 | speed 3 | speed 5 | speed 8 | speed 10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | `9,460` | `162` | `87` | `78` | `50` |
| ribbon | `19,634` | `19,582` | `19,541` | `19,531` | `49` |
| torus | `9,236` | `189` | `89` | `81` | `51` |
| fan | `8,612` | `143` | `85` | `76` | `51` |

Two shapes, both new. The ribbon's is roughly one allocation per vertex
(`19,460` of them) at every EdgeBreaker speed and gone at speed 10 -- so it is
in the EdgeBreaker connectivity path on a mesh where every vertex is on a
boundary, which is where the `7.9%` memory-shaped leaf was seen and never
chased. The other is speed 0's `8,600-9,500` on the families that otherwise
allocate under 200: the constrained multi-parallelogram predictor, allocating
about one per vertex of its own.

**The load counts put the two sides at exact parity on the traversal.**
Instrumented C++ (a *copy* of the reference, never the pinned build) against
the Rust feature, one encode of the grid at speed 5:

| accessor | C++ | Rust |
| --- | ---: | ---: |
| `swing_left` | `116,760` | `116,760` |
| `swing_right` | `54,908` | `54,908` |
| `left_corner` / `right_corner` | `27,266` | `0` |
| `opposite`, called directly | `121,670` | `175,822` |
| **`opposite_corners` loads, total** | **`320,604`** | **`347,490`** |
| `corner_to_vertex_map` loads | `543,028` | `308,378` |
| `vertex_corners` loads | `9,214` | `9,214` |

The swing counts match **to the call**, and so does `vertex_corners`. What
does not: the port makes `26,886` more `opposite_corners` loads -- `8.4%`, and
`8-9%` on all four families -- and `43%` *fewer* `corner_to_vertex_map` loads.

The first explanation to go was the obvious one. This port answers the
sentinel with the lookup's own bounds check where C++ branches first, so the
surplus should have been loads at out-of-range indices; a counter for exactly
those reported **zero** on all four payloads. The surplus is real loads at
valid indices, about `1.5` per face, and the port reaches them through
`opposite` directly where C++ routes `27,266` of its own through
`GetLeftCorner`/`GetRightCorner` -- accessors this port has and its encoder
never calls. Since both forms are one load, that routing is not the surplus
either; it only accounts for where the calls are spelled.

So the encoder has a call-count anomaly of the same kind as decode's round
two, an order of magnitude smaller: `8-9%`, uniform across topologies, not
explained by any fusion or sentinel difference, and not yet localized to a
call site. Reading the two call graphs side by side is what localized decode's,
and it is what this needs.

Method note: **the metric has to survive the port's own optimizations.** A
per-method comparison would have shown `next` and `previous` far below C++'s
counts and `swing_left` at parity, all three of which are artifacts of fusing
`Opposite(Next(c))` into one lookup. Counting loads -- the same event on both
sides regardless of how many function calls wrap it -- is what makes "exact
parity on the traversal" a statement about work rather than about spelling.

### One Allocation Per Vertex, On The One Family That Was Behind

The diagnostic pass put the boundary ribbon at `19,541` allocations per encode
against a grid's `87`, at every EdgeBreaker speed and none at speed 10. Three
instruments in sequence turned that into a call site, and the order matters
because the first one was the wrong tool:

- **Backtraces first, and they were useless.** `SAMPLE_ALLOC` captures a stack
  per allocation, so a budget of 64 stacks is spent on whatever the encode
  allocates first -- buffers, attribute clones, the corner table -- none of
  which is the thing repeating twenty thousand times.
- **A size histogram named it in one run.** `19,460` allocations of exactly
  `16` bytes, against a `19,460`-vertex mesh: one per vertex, and `16` bytes is
  what a `Vec` of a four-byte element asks for on its first growth.
- **Narrowing the sampler to that one size** then gave 64 stacks that all say
  the same thing.

`dfs_visit_from_corner_cpp` opened with `let mut corner_stack = Vec::new()`,
and it is called once per seed corner. On a mesh where every vertex sits on a
boundary, that is once per vertex -- a fresh four-element allocation for a
stack that never holds much, twenty thousand times, thrown away each time.
The stack now lives in the caller and is cleared rather than allocated. Same
traversal, same order, same bytes out.

`encode_matrix`, five rounds of 80 iterations, pinned 1.5.7:

| payload | speed | allocations | Rust before | Rust after | ratio before | ratio after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ribbon | 3 | `19,582` -> `125` | `2,913` | `2,471` | `0.98x` | `1.14x` |
| ribbon | 5 | `19,541` -> `84` | `2,577` | `2,156` | `1.03x` | `1.22x` |
| ribbon | 8 | `19,531` -> `74` | `2,411` | `2,032` | `1.04x` | `1.23x` |

`-14%` to `-16%` on the ribbon, against a `2.4-6.3%` spread, with grid, torus
and fan measured in the same run as controls and unmoved (`1.31-1.32x` at
speeds 3-8, within their own spread of before). Every cell's two output sizes
still match.

This closes the last cell in the matrix that was not clearly ahead: **no
family is at or below parity at any speed now.** It also retires the `7.9%`
"memory-shaped leaves on the ribbon" entry that had been carried unexplained
since the encoder's first profile -- it was one `Vec::new`.

What it does not close: **speed 0 still allocates `8,600-19,600` times on
every family**, unchanged by this and untouched. That is the constrained
multi-parallelogram predictor, allocating about one per vertex of its own, and
it is now the largest allocation count left.

Method note: **match the instrument to the shape of the count, not to the
question.** "Where does this allocation come from" reads like a job for a
backtrace, and a backtrace budget is exactly the wrong shape for a count that
scales with the input -- every stack it can afford is spent before the
repeating one starts. The histogram costs one counter per size and answered it
outright.

### Four Bools On The Heap, Once Per Vertex

The previous round left speed 0 allocating `8,600-19,600` times per encode on
every family, against under `200` everywhere else, and named the method that
had just worked: histogram first, then narrow the sampler to the size the
histogram reports. Run on the grid at speed 0 it took two commands.

**`8,836` allocations of exactly `2` bytes**, plus `378` of `1` byte -- against
`9,216` vertices. Narrowing the sampler to two bytes put all of them in
`MeshPredictionSchemeConstrainedMultiParallelogramEncoder`, at

```rust
let mut excluded = vec![true; num_parallelograms];
```

`num_parallelograms` is bounded by `MAX_NUM_PARALLELOGRAMS`, which is `4`, and
the line runs once per vertex. So the encoder was going to the heap for at
most four bools, per vertex, and the two sizes in the histogram are simply how
many parallelograms that vertex had. It is now a fixed array sliced to length,
and `next_permutation` takes the slice.

`encode_matrix`, five rounds of 80 iterations, pinned 1.5.7:

| payload | speed | allocations | Rust before | Rust after | spread | ratio before | ratio after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | 0 | `9,460` -> `247` | `4,046` | `3,716` | `9.8%` | `1.51x` | `1.64x` |
| ribbon | 0 | `19,634` -> `177` | `5,422` | `4,674` | `6.2%` | `1.32x` | `1.53x` |
| torus | 0 | `9,236` -> `312` | `4,728` | `4,415` | `2.1%` | `1.51x` | `1.62x` |
| fan | 0 | `8,612` -> `212` | `3,459` | `3,186` | `1.2%` | `5.96x` | `6.66x` |

`-6.6%` to `-13.8%`, with speeds 3 and 5 measured in the same run as controls
and unmoved. Read the spread column honestly: torus, fan and ribbon are
resolved several times over, **grid's `8.2%` is not** -- its own spread that
round was `9.8%`, so the grid row is consistent with the others rather than
independent evidence. The allocation counts are exact, and they are the same
number on all four.

Speed 1 gains the same way (`1.66x`, `1.57x`, `1.69x`, `8.06x`), which is the
expected shape: 0 and 1 are the only speeds running this predictor.

Taken with the ribbon's `Vec::new` one round earlier, the pattern is worth
naming: **both were a container allocated inside a per-element loop for a
payload that never grows** -- a four-element stack and a four-bool mask. Neither
is visible in a profile, which reports them as `memset` and `RawVec::grow_one`
with no source line, and neither is visible in a total allocation figure until
something else on the same run allocates two orders of magnitude less. The
size histogram finds both in one command because a per-element allocation is
one size repeated, and that is a shape nothing else in an encode has.

### The Ring Walked Twice, And A Ceiling Estimated Wrong

The diagnostic pass put `break_non_manifold_edges` at `43-49%` of the table
build on **every** family, including three with no non-manifold edge at all.
The mechanism was visible in which family was cheapest: the ribbon, whose
vertices have valence 3 and hit the boundary on the first step, was the
cheapest of the four despite having the most corners, while grid, torus and
fan -- full interior rings -- were the expensive ones. So the cost was the
walk, and each pivot's ring is walked about twice: once swinging left to find
the leftmost corner, once swinging right to record.

**The two passes visit the same corners in opposite orders**, so the first can
be recorded and replayed instead of swung back. That is exact rather than
approximate: `swing_right(swing_left(x)) == x` because `previous(next(o))` is
`o`, `previous(next(x))` is `x`, and `opposite` is an involution --
established by `compute_opposite_corners` and preserved here, which only ever
clears **both** directions of an edge. The recording order the "first match
wins" rule depends on is untouched, because the replay produces the same
corners in the same order the right-swinging pass would have.

Stage timings, medians of 200 builds, two runs per condition:

| stage | before | after | |
| --- | ---: | ---: | ---: |
| grid `break_non_manifold` | `318`, `317` | `275`, `276` | `-13.2%` |
| torus `break_non_manifold` | `359`, `359` | `323`, `324` | `-9.8%` |
| grid `init`, whole | `656`, `653` | `602`, `603` | `-8.0%` |
| torus `init`, whole | `830`, `824` | `787`, `786` | `-5.2%` |

The other two stages sat still across the same runs (`compute_opposite_corners`
`145`->`141`, `compute_vertex_corners` `193`->`186` on the grid), which is the
control this measurement needed and got for free from the split.

**The ceiling was estimated at `2x` and came in at `1.13x`, and the reason is
worth keeping.** Halving the walks does not halve the function, because the two
passes are not the same price: the left pass does one swing per corner and
nothing else, while the right pass does a swing *plus* a `next`, a
`corner_to_vertex_map` read, a `previous`, a sink-slot lookup and a slot
write. Removing the cheap pass removes about a sixth of the per-corner work,
which is what `-13%` is. The estimate came from counting *passes* when the
thing that costs is *work per corner* -- a mistake with the same shape as
counting method calls when the thing that costs is array loads, two rounds
earlier.

At `~45%` of `init` and `init` at `~45%` of a position-only encode, this is
`2-3%` of an encode, which the whole-encode harness cannot resolve -- its
spread on these payloads that round was `7-22%`. The stage split is the
measurement here, and it is the reason the change is reported at all rather
than lost in a whole-encode run that would have said nothing either way.
`break_non_manifold_edges_matches_the_list_form` covers the traversal change
too, since the list form it compares against keeps the original double swing;
breaking the replay's index deliberately makes it fail.

### The Surplus Was Mine, And Splitting The Counter Found It

The diagnostic pass left the port making `26,886` more `opposite_corners`
loads than C++ on the grid -- `8-9%` on all four families -- with the swing
counts at exact parity and no explanation. Two candidate mechanisms had
already been ruled out by measurement. What found it was one more counter:
splitting `opposite` into loads made **inside the table build** and loads made
**by the encoder**.

| grid, speed 5 | C++ | Rust |
| --- | ---: | ---: |
| `opposite`, from the encoder | `121,670` | `121,672` |
| `opposite`, building the table | -- | `54,150` |

The encoder halves agree **to two calls out of 121,670**. The entire surplus
was in `break_non_manifold_edges`, at exactly one load per corner of the mesh
-- `18,050` faces, `54,150` corners -- and it was introduced by this document's
own fan round: moving the sink-vertex scan to an index hoisted

```rust
let opp_edge_corner = self.opposite(edge_corner);
```

out of the branch C++ computes it in. Upstream evaluates it only after a
matching sink vertex is found; the index version evaluated it before deciding
whether there was one. Restored to its branch, the count goes from `54,150` to
`8,836` -- the number of interior vertices, where the ring closes and the sink
vertex genuinely repeats.

With this and the replay one round earlier, the port now makes **fewer**
`opposite_corners` loads than C++ on every family: `257,619` against `320,604`
on the grid, where the pass started at `347,490`.

Stage timings, medians of 200 builds, two runs per condition: grid
`break_non_manifold` `275`,`276` -> `263`,`263`, torus `323`,`324` ->
`311`,`311`. Read that against the noise floor the same runs show -- the
untouched `compute_vertex_corners` moved `186`->`191` across them, `2.7%` --
and the honest statement is that the `-4%` is consistent and reproducible but
only modestly clear of it. **The load count is the evidence here**: `45,314`
loads removed per encode is exact and does not have a spread.

Two things worth carrying:

- **A call-count anomaly can be the port's own last change.** This one was
  eight rounds old, uniform across topologies, and looked like a structural
  difference between two encoders. It was a lookup that moved three lines.
  Nothing about `8-9%, uniform` distinguished "upstream does less" from "we
  regressed"; only splitting the counter did.
- **Where a counter is read matters as much as what it counts.** One number
  for `opposite` said the port did `8%` more work and pointed nowhere. The same
  number split by caller said the encoder was at parity to two calls and the
  table build carried all of it, which named the function, the line, and the
  round that introduced it.

### The Fold, Sized First And Rewritten Twice

The backlog carried `position_bounds_from_attribute`'s inner fold as a
call-per-scalar shape worth revisiting, with the note that its share after the
previous round's fix was unmeasured. Sizing it first was the whole point of
that note, and it changed what the round was worth doing:

| payload | fold | `build_encoded_mesh_info`, whole | share of encode |
| --- | ---: | ---: | ---: |
| grid | `20-22` | `56-67` | `1.4%` |
| ribbon | `43-44` | `106-112` | `2.0%` |

So the fold is `1.4-2.0%` of an encode, not the `10.9%` the ribbon showed
before the round that removed the two extra passes around it. Anything found
here is worth a fifth of a percent of an encode, and that is the number the
round has to be read against.

**The first rewrite made it `65%` slower.** Hoisting the per-point work into a
closure -- one that captures `min` and `max` mutably and is called from two
loops split on `point_ids.is_empty()` -- took the grid from `20` to `33` us and
the ribbon from `43` to `70`. The intended savings were real and the
restructuring around them cost more than they were worth; the accumulators no
longer stay where the compiler wants them once a closure owns them.

**The second kept only the part that was actually the idea.** A point's three
components are twelve contiguous bytes, so one fixed-size slice replaces three
offset computations and three bounds checks per point. Same loop shape as
before, same `is_empty` test per iteration, nothing restructured:

| payload | before | after | |
| --- | ---: | ---: | ---: |
| grid | `22`, `20` | `18`, `18` | `-12%` |
| ribbon | `44`, `43` | `38`, `38` | `-12%` |

Two runs per condition, same probe placement on both sides, and the numbers
repeat exactly. `-12%` of `1.4-2.0%` is about `0.2%` of an encode, which no
whole-encode run here will ever show; the function-level probe is the
measurement, and the honest claim is that **the function got cheaper and the
encode did not measurably.**

Worth carrying: **sizing first is what keeps a rewrite proportionate.** The
`65%` regression came from treating a `1.4%` line as worth restructuring
around, which is how a loop acquires a closure it did not need. Knowing the
share beforehand would not have prevented writing it, but it does say
immediately that the answer to a `65%` regression is to take the
restructuring back out rather than to tune it.

### Decode, Re-Taken Against A Pinned Reference -- And It Is Behind

`decode_matrix` is the decode side of `encode_matrix`, sharing its payload
loader, its median-and-spread reporting and its encoder options. Each cell
encodes once with the Rust encoder, then decodes the same bytes on both sides
interleaved, and compares the point and face counts per cell. It exists
because decode's stage attribution has been marked history in this document
since three rounds landed on it, and re-taking it used to mean a process per
cell.

The first run corrects the record in a direction this document has not had to
report before. Five rounds of 40 iterations, pinned 1.5.7:

| payload | speed 0 | speed 3 | speed 5 | speed 8 | speed 10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | `0.92x` | `0.92x` | `0.85x` | `0.89x` | `1.55x` |
| ribbon | `0.78x` | `0.58x` | `0.55x` | `0.54x` | `1.32x` |
| torus | `1.00x` | `0.95x` | `0.84x` | `0.85x` | `1.57x` |
| fan | `0.91x` | `0.95x` | `0.97x` | `0.91x` | `1.53x` |

**Decode is behind C++ on every EdgeBreaker cell of this matrix**, and ahead
only at speed 10, where the sequential decoder runs. That is not what the
opening section of this document says, and the reason is the warning at the
top of it: every decode figure predating the pinning warning was taken against
the patched reference that is `4.8x` slower. Those numbers were never
retracted for decode the way they were for encode, because nothing had
re-taken them. This does.

**The ribbon's cell was the worst in either matrix, and it was the same bug the
encoder had.** `19,515` allocations per decode against a torus's `57`, at
`0.55x`. The size histogram said `19,459` allocations of `4` bytes, and
narrowing to that size named
`corner_traversal::traverse_from_corner`, which opened with
`let mut corner_stack = vec![start_corner];` and is called once per seed
corner. On a mesh where every vertex is on a boundary, that is once per
vertex.

This is the third instance of one shape -- the encoder's depth-first walk, the
constrained predictor's exclusion mask, and now the decoder's traversal -- and
all three were a container allocated inside a per-element loop for a payload
that never grows. The stack moved to the caller:

| payload | speed | allocations | Rust before | Rust after | ratio before | ratio after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ribbon | 5 | `19,515` -> `58` | `1,662` | `971` | `0.55x` | `0.94x` |
| ribbon | 8 | `19,517` -> `60` | `1,501` | `871` | `0.54x` | `0.93x` |

`-42%`, with torus and grid measured in the same runs as controls and unmoved
(`0.84x`->`0.85x`, `0.85x`->`0.89x`, both within their spread). The ribbon's
own spread stays wide -- `44-55%` even at 200 iterations, which is worth
noting rather than smoothing over -- but the move is an order of magnitude
larger than that, and the allocation count is exact.

What this leaves is the real finding: **decode is `0.84x` to `0.94x` on every
EdgeBreaker cell**, uniformly, after the one outlier is fixed. Uniform is a
different problem from one topology being slow, and none of the encode-side
work applies to it. That is now the largest open item in this document, and
it is stated here as measured rather than as explained.

### Decode's Gap Is Not Work: The Load Counts Are At Parity

The decode matrix left `0.84-0.94x` on every EdgeBreaker cell, uniform across
four topologies, with nothing from the encode campaign pointing at it. The
first step was the metric that produced decode's two largest historical wins:
exact load counts against the instrumented C++ copy, split by caller the way
the encoder's surplus needed.

One decode of the grid at speed 5:

| accessor | C++ | Rust |
| --- | ---: | ---: |
| `opposite`, called directly | `36,100` | `36,100` |
| `opposite`, building the table | -- | `0` |
| `left_corner` | `9,216` | `9,216` |
| `right_corner` | `18,050` | `18,050` |
| `swing_right` | `280` | `280` |
| `swing_left` | `9,402` | `9,308` |
| `left_most_corner` | `18,426` | `18,426` |
| **`corner_to_vertex_map` loads** | **`199,211`** | **`199,211`** |
| **`opposite_corners` loads, total** | **`73,048`** | **`72,954`** |

Five of the eight are exact. The vertex map is exact to the load out of
`199,211`. The one difference is `swing_left`, at `94` calls out of `9,402`,
and the port comes out `94` loads **under** C++ overall.

**So the two decoders do the same table work, and the gap is not work done.**
That rules out the entire class of explanation that produced rounds two and
three -- a traversal nobody read, a scan done twice -- and it rules it out by
measurement rather than by inspection. Whatever the `10-15%` is, it is per-call
cost, memory behaviour, or something outside the corner table.

The allocation figures point at the second of those, and this document already
sized it. A grid decode allocates `2.4` MB for a mesh whose decoded form is
about `330` KB, and the size histogram shows the shape round four described:
twelve allocations of `num_vertices * 4` (`36,864` bytes here), four of
`num_vertices * 12`, and a handful of face-sized buffers. Round four then
measured what that costs by swapping the global allocator in the harness:
`19.6%` to `30.2%` on decode, at `60-100x` the build-to-build spread.

That is the same order as the gap, from the same side of it, which makes the
one-sided allocator comparison this document has carried as an open decision
the thing that now blocks the answer:

- If the C++ reference's CRT allocator is materially better than Rust's
  default on Windows, `0.84-0.94x` on loads-identical code is what that looks
  like, and the port's answer is an allocator choice its consumers make -- not
  a code change.
- If it is not, then `19.6-30.2%` of the Rust decode is recoverable by
  allocating less, and the twelve `num_vertices * 4` buffers are where to
  start.

Nothing here distinguishes those, and no amount of Rust-side profiling will:
the measurement that separates them is **both sides swapping allocators**,
which needs the C++ build to link one too. That is the next step, and it is a
build question rather than a code one.

Method note, and it is the same one twice now: **a metric that comes back at
parity is a result, not a failed measurement.** The load comparison cost one
patched header and two runs, and what it bought was the elimination of every
hypothesis of the form "the port does more work here" -- which is where the
previous decode rounds all landed, and which would otherwise have been the
obvious place to spend the next week.

### Allocation Pressure In The Core, Independent Of Who Wins The Allocator

The allocator question above decides how to *read* the decode ratio; it does
not decide whether the core should allocate less. Less pressure wins under
either allocator and for every consumer, so it is worth doing while that
comparison stays open. What follows is the first pass, and it is reported with
its result rather than its intent.

**A dead traversal was looked for and is not there.** Twelve allocations of
`num_vertices * 4` per decode had the shape of round two's finding -- two
traversal generators both running -- so the generators were counted directly:
one per decode, `generate_point_ids_and_corners_dfs` into
`..._dfs_for_table`, with `per_decoder_traversal = 0`. The prediction-degree
generator does not run at speed 5 at all. Hypothesis closed for the cost of
one probe, before any code moved.

**What was there was six copies of one block.** Each attribute predictor's
setup did

```rust
data_to_corner_map.resize(num_points, 0);
...
data_to_corner_map.copy_from_slice(map);
vertex_to_data_map.resize(map.len(), 0);
vertex_to_data_map.copy_from_slice(map);
```

on arrays the mesh decoder's own traversal had already built and handed down
as overrides, and which nothing writes to afterwards -- so two allocations the
size of the point and vertex counts, plus two `memcpy`s, per attribute, to own
a copy of something read-only. The same block stood **six times**, once per
predictor method, differing only in comments. It is now one helper that
borrows the overrides and fills the owned vectors only when there is nothing
to borrow.

`decode_matrix`, grid at speed 5: `57` allocations and `2,419` KB per decode
become `54` and `2,347` -- exactly the two `36,864`-byte buffers, gone. The
file loses `158` lines net.

**The clock did not move.** `0.85x` to `0.88x` on the grid and `0.84x` to
`0.85x` on the torus, both inside their spread. That is the honest result and
it is worth stating plainly rather than quoting the allocation count as though
it were a speedup: three allocations out of fifty-seven is not where a
`10-15%` gap lives. The change stands on the code it deletes and the pressure
it removes, not on a measurement it did not produce.

Worth carrying: **"fewer allocations" and "faster" are separate claims, and a
round that delivers the first should not be written up as the second.** The
three per-element allocations earlier in this document each moved the clock by
`12-42%` because they scaled with the mesh; this one is a constant two per
attribute, and constants do not show up next to a per-vertex loop no matter how
satisfying the diff is.

### How Much Of Decode's Gap Is The Allocator: About Half, And All Of The Variance

With the load counts at parity, memory behaviour was the remaining candidate,
and the way to test it without touching `draco-core` is to swap the allocator
under the harness. `Counting` is now generic over what it wraps, so the
example decides -- `--features mimalloc` against the same pinned C++ in the
same process, which is what the older one-sided figure could not do.

`decode_matrix`, five rounds of 200 iterations:

| payload | speed | C++ | Rust, platform | Rust, mimalloc | ratio, platform | ratio, mimalloc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | 5 | `540` | `614` | `580` | `0.88x` | `0.93x` |
| grid | 8 | `489` | `561` | `521` | `0.87x` | `0.94x` |
| torus | 5 | `630` | `748` | `716` | `0.85x` | `0.88x` |
| torus | 8 | `556` | `641` | `612` | `0.87x` | `0.90x` |
| fan | 5 | `537` | `555` | `528` | `0.97x` | `1.02x` |
| fan | 8 | `467` | `508` | `479` | `0.92x` | `0.98x` |

The C++ column is the control and it does not move -- same binary, same
allocator, both runs.

**Two findings, and the second is the more useful one.**

`4.3%` to `7.1%` of the Rust decode is the platform allocator, which closes
roughly half of a `13%` gap and leaves the rest somewhere else. So the answer
to "is decode behind because of the allocator" is *partly*, and the honest
form of the earlier open question is now: `6-10%` remains after the allocator
is taken out of the picture.

And **the run-to-run spread collapses**: the grid's Rust side goes from
`47.5%` to `1.1%` at speed 5, `7.0%` to `1.7%` at speed 8, the torus from
`6.8%` to `0.6%`. Every wide spread this document has reported on the decode
side was the platform allocator's variance, not the decoder's. That is worth
more than the `5%`: it means a decode measurement taken under mimalloc can
resolve changes an order of magnitude smaller than one taken without it.

**This also retires a number.** Round four measured the same swap at `19.6%`
to `30.2%`. It is not reproducible now and should not be quoted: since then
this document removed a per-vertex allocation from the decoder's traversal and
two per-attribute copies from the predictors' setup, taking a position-only
decode from `137` allocations to `54`. The allocator's leverage fell because
there is less for it to do -- which is the intended outcome of those rounds,
stated as a number for once rather than as a hope.

Method note: **a swap that isolates one variable is worth building properly
once.** The earlier figure came from an ad-hoc binary that is not in the
repository, could not be re-run, and compared against a differently-built C++.
This one is a feature flag on a committed harness, runs against the pinned
reference in the same process, and carries its own control column.

### Where Decode's Time Actually Is, And Two Symbols That Lie

The allocator took `5%` and most of the variance; the rest needed a profile
rather than another ratio. Phase timings first, grid at speed 5 under
mimalloc, so the shares below are of something known:

| phase | grid | torus |
| --- | ---: | ---: |
| connectivity | `250` | `310` |
| attributes | `350` | `430` |
| -- of which the DFS traversal generation | `68` | `102` |
| -- of which `decode_values` | `182` | `243` |
| ---- of which entropy symbols | `92` | `127` |
| -- unaccounted setup | `~100` | `~85` |

Then `samply` on `decode_loop`, 3,000 decodes, self time:

| % | function |
| ---: | --- |
| `14.6` | `EdgebreakerConnectivityDecoder::decode_connectivity` |
| `10.0` | `symbol_encoding::decode_raw_symbols` |
| `9.4` | drop glue (two merged symbols) |
| `5.6` | `InternalTraversalDecoder::decode_symbol` |
| `5.3` | `MeshPredictionSchemeParallelogramDecoder::compute_original_values` |
| `5.1` | `corner_traversal::traverse_from_corner` |
| `3.6` | `CornerTable::try_grow_to_face` |
| `3.4` | `memset` |
| `2.9` | `AttributeQuantizationTransform::inverse_transform_attribute` |

**About `15%` of a decode is memory management** -- drop glue, `memset` and
`RtlCopyMemory` together -- against `54` allocations and `2.29` MB. That is
the concrete form of the pressure argument, and it is larger than the whole
remaining gap against C++.

**Two of the entries above are lies, and the reason generalises.** This build
merges identical LLVM functions, so a merged symbol carries *one*
instantiation's name for code reached from many places:

- `quicksort::<..., RAnsSymbolEncoder::create::{closure#0}>` at `2.2%` reads
  as an encoder building a symbol table during a decode. There is no such
  call. Caller attribution puts the samples under `traverse_from_corner`, and
  neither that function nor the generator it serves contains a sort at all --
  the name belongs to some other `sort_by::<[usize]>` the linker folded it
  into.
- `drop_glue::<[Vec<bool>; 4]>` at `4.7%` reads as the constrained
  multi-parallelogram predictor's crease state being freed, which cannot
  happen at speed 5 where the parallelogram predictor runs. Same cause.

So in this build a symbol *name* is evidence of a type's layout, not of a call
site. Both were chased to the source before being dropped, at two greps each --
cheaper than the alternative, which is optimizing a function that never runs.

**One change tried and rejected.** `try_grow_to_face` runs once per face and
calls `Vec::try_reserve` on both tables, though `decode_connectivity` reserves
the whole table up front from a bound it already trusts, so the reserve is
redundant in the common case. Guarding it behind a capacity check measured
`584` -> `593` us on the grid and `723` -> `735` on the torus, paired in one
session: no gain, possibly a small loss, and that round's spreads were `9-29%`
so neither reading is resolved. `try_reserve` against sufficient capacity
already compiles to the comparison the guard adds. Not kept.

Worth recording about the measurement itself: **the `1%` spreads mimalloc gave
one session did not reproduce the next.** Same command, same payloads, and the
C++ side came back at `50%` spread with the Rust side at `9-29%`. Whatever
quietened the machine earlier was not the allocator alone, and a change worth
`2%` needs a session that can show `2%` -- checked at the time, not inherited
from a previous run.

### The Setup Nobody Had Split, Split

Three questions the previous round left open, closed in one session
(`68eb30b`, `e53cee6`, `5fded47`). Rust-side spreads under mimalloc were
`0.3-4%` throughout; every paired A/B below is two binaries interleaved
`A B A B` in one session with the pinned C++ as control.

**The unidentified large buffers all have names now.** One
`SAMPLE_ALLOC_MIN=100000` run resolved every size the last round listed:
`149,784` x2 is the corner table's two arrays at their input-bounded initial
reservation (`try_reserve_faces`), `299,568` x2 is the same two arrays after
Vec doubling grew them past it mid-decode, `216,600` is the mesh's face array,
and the four `110,592`s are the symbol buffer, the integer values, the
portable attribute and the dequantized target -- all legitimate. The
`36,864`-class ten are the traversal work arrays plus the mapping
intermediate; backtraces there resolve to inlined mush, but the sizes match
the known `num_vertices * 4` locals line by line.

**The doubling overshoot is gone** (`68eb30b`): when growth passes the
reservation, `try_grow_to_face` now targets the smaller of doubling and the
header's declared face count -- exact for a truthful header, no worse than
doubling for a lying one. Grid alloc traffic `2290 -> 2185` KB per decode
(counted). The clock could not resolve it: the paired A/B read `+1%` with the
control steady, which is inside this project's measured `1.4-3.1%`
two-binary layout term, and a near-identical micro-change in the same
function was already measured unresolvable last round. Kept for the memory
shape, claimed for nothing else.

**The `~100` us of unattributed attribute-phase setup is attributed.** A
five-block phase probe (grid+torus average, speed 5, mimalloc): parse `0.3`,
per-decoder setup `90` (which is the DFS traversal generation itself, already
in the table above), `decode_values` `238`, the sequencer's mapping fix `42`,
portable-pending copies `4`. So the "unaccounted" block was two things
hiding in plain sight: the traversal was being counted twice under different
names, and the mapping fix was real and unlisted.

Two changes came out of that split:

- `e53cee6` removes the identity map fill EdgeBreaker setup wrote one
  fallible call per point per attribute, which the sequencer's mapping fix
  then overwrote entirely -- work upstream never does. Torus `-0.7%`, grid
  noise, same sign in most pairs.
- `5fded47` rebuilds the mapping fix itself: the map is assembled once as
  the attribute's own representation (a `Vec<AttributeValueIndex>` with
  INVALID for unreached points, half the size of the old
  `Vec<Option<...>>` intermediate) and handed to each attribute as one slice
  copy, instead of one fallible call per point per attribute. Torus
  `744 -> 729` us, `-1.9%`, same sign in all four pairs; grid `-0.8%`.

After the round, the mimalloc matrix reads grid `0.91-0.92x`, torus
`0.86-0.88x`, ribbon `0.97-0.99x`, fan `0.96-1.01x` -- but the C++ side's
spread was `13-49%` in that run, so those ratios are directional, not
settled. The Rust-side absolutes are the numbers to compare next session:
grid `584`/`524` us at speeds 5/8, torus `730`/`625`, ribbon `899`/`810`,
fan `526`/`481`.

### Bytes, Not Count: What The C++ Allocator Actually Pays For

The mimalloc harness collapses spread, and it also *masks the cost under
study*: the same two copy removals that read `0-2%` under mimalloc read
`3-4.6%` under the System allocator. So this round measured under System
(spreads `2-15%` on the quiet payloads; the grid stayed noisy) and used the
allocation counters -- which are deterministic -- as the primary metric.
Five changes landed (`64680ea`, `5fcf9e4`, `6d2a2cf`, `e4e0063`, `ac7ca7f`),
one instrument (`d7225e1`).

**The decisive number came from instrumenting the C++ side.** The bridge now
counts C++ allocations behind `DRACO_BRIDGE_COUNT_ALLOCS=1` (a counting build
is never a timing build): C++ 1.5.7 makes **more** allocations than the port
-- grid `78` vs `46`, torus `85` vs `50` -- and moves **fewer bytes**: grid
`1261` vs `1566` KB, torus `1241` vs `1536`, ribbon `1779` vs `3208`. The
"fewer allocations" direction is exhausted; the open question is bytes, and
on the ribbon the surplus is `1.4` MB.

What landed, System-allocator paired A/Bs, sign-consistent unless noted:

- `64680ea` -- the DFS traversal cache was cloned even when no later decoder
  would read it (three point-sized arrays per single-attribute decode), and
  `copy_point_mapping` rebuilt the portable map per point instead of one
  slice copy. Grid `897 -> 860` us (`-4.6%`), torus `-4%`, 11/12 pairs.
- `5fcf9e4` -- the edgebreaker processed-corner list and vertex-to-corner map
  were `to_vec()`d out of a decoder that was dropped on the next line;
  `mem::take` instead. Torus `-4%`, grid `-3%`, 11/12 pairs.
- `6d2a2cf` -- `decode_raw_symbols` grew past its input-bounded reserve one
  push at a time; growth now capped at the declared count (reached only
  after a capacity of real symbols, so a lie buys nothing beyond doubling).
  Ribbon `-2.5%`; torus untouched, as its symbols fit the reserve.
- `e4e0063` -- the corner-table reserve ratio went `2 -> 4` faces per byte:
  the `min` against the declared count means the ratio never inflates a
  truthful file's reservation, and at `2` the grid (2.89 faces/byte) paid a
  whole-table reallocation. Grid traffic `1935 -> 1566` KB, allocations
  `49 -> 46`; clock unresolved that session.
- `ac7ca7f` -- the seam corner table is borrowed, not cloned, per decoder.
  No seeded payload exercises the path; landed on the borrow checker's
  evidence alone, no number claimed.

Standing after the round, System allocator, seven rounds
(`grid`/`ribbon`/`torus`/`fan`): `0.92/0.98/0.87/1.00x` at speed 5,
`0.91/0.95/0.90/0.94x` at speed 8, `0.92/0.88/1.00/0.90x` at speed 0 --
from `0.85/0.75/0.81/0.93x` (speed 5) at the start of the session.

### In-Place Prediction: The Values Buffer Folds Into The Corrections

The largest byte surplus the counting round named was the separate `values`
vector: C++'s sequential integer decoder runs inverse prediction on one
buffer (its `in_corr` and `out_data` are the same pointer), while the port
allocated `corrections`, then a zeroed `values`, and wrote across. `bbbe34e`
changes the decode contract to single-buffer: `compute_original_values(data,
..)` takes the corrections and leaves the values, and every scheme qualifies
because each entry reads its correction only at the offset it is about to
write, with predictions drawn from entries already reconstructed -- the same
invariant C++'s aliasing already relied on. The vestigial `CorrType`
parameter left the decode traits with it (breaking change to `draco-core`'s
public trait surface; the workspace is ~150 commits unpushed ahead anyway).

Counters (deterministic, `ALLOC=1`, per decode at speed 5): grid `1566 ->
1458` KB, ribbon `3208 -> 2980`, torus `1536 -> 1431`; allocation counts
`46 -> 44` / `45` / `50 -> 48`. Exactly the predicted one allocation plus
one memset per predicted attribute.

Clocks (System allocator, 4 interleaved pairs, paired per-round differences,
C++ column as control): ribbon speed 5 `-99/-82/-111` us in the three pairs
after warm-up (about `-8%`, control moved < 2%) -- the ribbon cell reads
`1.01x` after the change. Torus speed 5 `-1/-19/-16/-44` us, small but
sign-consistent. Grid speed 5 mixed-sign, lean win inside the spread. All
speed-0 cells and the fan: null, as expected -- the fold removes setup
cost, not per-value work, and speed 0's time is dominated elsewhere.

Standing after the round (System, spot check): speed 5
`0.95/1.01/0.93/1.01x` (`grid`/`ribbon`/`torus`/`fan`), speed 0 unchanged
within noise.

### The dhat Round: Reserves Undershooting The Entropy Floor

The `decode_dhat` example (dhat as the global allocator, one decode inside
the profiled region -- never a timing build) gave the ribbon's surplus
per-site names. Every remaining removable byte was the same shape: an
input-derived initial reserve undershooting, then a whole-buffer
reallocation whose copy dhat counts and C++ never pays. The ribbon is the
worst case by construction: a near-pure strip entropy-codes its
connectivity at `6.0` faces per byte (the corner-table ratio sat at `4`)
and its corrections at `2.7` symbols per *bit* (the symbol reserve sat at
one per bit).

`77d2c4c` raises both dials: corner table `4 -> 8` faces per byte, symbol
reserve `8 -> 32` per byte. The `min` against the declared count still
means a truthful file never over-reserves; the hostile budgets are `288`
and `128` bytes per input byte, linear in the input. No ratio covers every
stream -- a degenerate symbol distribution makes both densities unbounded
-- so these stay measured dials, moved only when a payload shows the
undershoot.

Counters (`ALLOC=1`, per decode): ribbon speed 5 `2980 -> 2393` KB and
`45 -> 40` allocations (surplus over C++ `~1.2 -> ~0.6` MB), ribbon speed
0 `3587 -> 3206`, fan speed 0 `2129 -> 1621`. Clocks (System, 4
interleaved pairs, C++ column as control): ribbon speed 5 negative in all
four pairs (`-17..-101` us, `~-4%`), fan speed 0 `~-4%`, grid and torus
speed 0 sign-consistent small wins against a control drifting the other
way; grid/torus speed 5 null, as their reserves never undershot.

The two-block site dhat left in the connectivity decoder turned out to be
the vertex-table reserve capping the declared vertex count at the face
bound directly: a strip has `V = F + 2`, the clip cost a doubling
reallocation of the whole vertex table for two vertices. `984ec8a` bounds
it by `min(declared, 3 * face_bound)` -- three vertices per face is the
geometric ceiling, proven rather than a dial. Ribbon speed 5 `2393 ->
2203` KB, allocations `40 -> 38`.

What dhat says is left on the ribbon after all three fixes (`~420` KB
over C++): the three parallel `77.8` KB traversal vectors -- the
already-catalogued B5 -- and buffers with C++ equivalents. The per-site
map is one `decode_dhat` run away at any time.

Speed 0 then repeated the whole shape one rung denser (`bb6159b`): the
valence coder pushes the ribbon's connectivity to `11.4` faces per byte
and its corrections to `4.4` symbols per bit, so the freshly raised dials
undershot again. Now `16` faces per byte and `64` symbols per byte --
speed 0 is the densest coding a Draco encoder produces, so this raise
should be the last the corpus can force; hostile budgets `576`/`256`
bytes per input byte. Ribbon speed 0 `3017 -> 2406` KB and `54 -> 50`
allocations (surplus over C++ `~360` KB), clocks 4/4 pairs negative
(`-14..-142` us, `~-6%`) with a flat control. The C++ counters at speed 0
put the other three families within `110-120` KB of C++, so their
remaining speed-0 gap (`0.89-0.92x`) is not memory -- the next instrument
there is the phase probe, not the allocator.

### Speed 0, Decomposed At Last

The phase probe is committed now (`19fd437`, `DECODE_PHASES=1` -- its
third insertion, so it stays), with the prediction-degree traverser under
the `setup` phase alongside the DFS. First speed-0 split (System, one
process, us/decode): grid `conn 522 / setup 301 / values 561 / mapfix
52`, ribbon `612/266/653/79`, fan `488/314/447/39` -- against speed 5's
grid `439/82/206/53`. Speed 0's own costs are the valence connectivity
(`+80..100` us), the constrained multi-parallelogram values pass
(`~2.7x` the parallelogram's) and the prediction-degree traversal
(`3.7-4.8x` the DFS).

But the C++ column pays those same algorithms, and the delta-of-deltas
says how much of the speed-0 gap is speed-0's own: C++ grid goes
`740 -> 1376` us from speed 5 to 0 (`+636`) while Rust goes `829 ->
1497` (`+668`), so grid's speed-0-specific shortfall is `~30` us -- the
rest is the same gap the speed-5 cell already carries. Fan's is `~70`,
ribbon's `~120` (before this session's dial fixes, which took ribbon's
back down). Closing the rest of speed 0 therefore mostly means closing
speed 5, and the instrument for what remains is per-stage comparison
against instrumented C++ or callgrind under WSL -- the same next step
the torus cell already waits on.

### Callgrind, Both Sides: The Gap Is Connectivity, Not Attributes

Every previous decode round measured a total and guessed at its parts.
This one lays the two decoders side by side per stage, and the answer
reverses a working assumption: **the attribute path is at parity or
better, and the whole instruction gap is in connectivity.**

**The instrument, and why it exists here.** `valgrind` has no Windows
port, so this ran under WSL2 Ubuntu (callgrind 3.26, rustc 1.98 -- the
same compiler as the Windows side). Callgrind attributes instructions to
functions by symbol, so no source patching is needed on either side: the
C++ stage names and the Rust stage names are simply read off. Draco 1.5.7
builds there in five minutes (`cmake -DCMAKE_BUILD_TYPE=Release
-DDRACO_TESTS=OFF`, `make`), and both drivers are committed --
`examples/dump_drc.rs` writes the exact bytes the matrices decode,
`examples/decode_drc.rs` and `cpp/decode_drc.cpp` each decode that file
and nothing else. Both were checked to decode to identical point and face
counts before a single number was read, and the wall-clock gap reproduces
under Linux (torus `0.85x`, grid `0.90x`, fan `0.86x`), so the phenomenon
being profiled is the one the Windows tables measure.

**The decomposition** (seeded grid, speed 5, one decode, C++ totals with
its ~1.6 MB of dynamic-linker startup removed):

| stage | C++ | Rust | |
| --- | ---: | ---: | --- |
| symbol loop, table sizing, points↔corners, raw symbols | `3.55M` | `8.53M` | **`2.4x`** |
| DFS traversal, mapping fix, prediction, dequantisation | `5.54M` | `6.22M` | `1.12x` |

Inside the attribute half the port is *ahead* on the traversal itself
(`1.93M` against C++'s `2.36M`) and behind on prediction (`2.11M` against
`1.72M`) and dequantisation (`811K` against `641K`). Multiplying the
instruction split by the phase probe's wall clock puts C++'s connectivity
near `289` us against the port's `439`, and C++'s attributes near `451`
against the port's `390` -- a net `+89` us, which is exactly the measured
grid gap. Two independent instruments agreeing to the microsecond is the
strongest attribution this campaign has produced.

**A caution that came with it.** The port executes about `1.5x` C++'s
instructions while running only `1.1x` slower, so instruction counts here
convert to time at roughly half their face value -- the landed fix below
measured `-8.4%` instructions and `-4.8%` clock. Quote both.

**What landed** (`2b94943`): `try_grow_to_face` grew the corner table
three corners at a time through `Vec::resize`, whose `extend_with` walks
the fill element-at-a-time behind a set-length-on-drop guard: `130`
instructions per face, `13.8%` of a grid decode, where upstream's
`CornerTable::Reset` fills both tables once and pays nothing per face.
The capacity is already reserved before the symbol loop, so the one-face
step became a fixed-size `extend_from_slice`. Callgrind: grid `17.24M ->
15.79M` (`-8.4%`), torus `-8.3%`. Paired System clocks, four interleaved
rounds, **all eight seeded cells negative** against a flat C++ control:
grid s5 `-4.8%`, fan s5 `-6.8%`, fan s0 `-5.5%`, the rest `-1.1` to
`-3.4%`.

**What the same scan then taught twice** (`c2f2178`, then `1a7dbb9`): the
corner table's consistency scan carried a comment claiming its
branch-free max reduction vectorises. Outlining the call under callgrind
priced it at `338,594` instructions -- `3.1` per element, which is
scalar. Unsigned 32-bit max is `pmaxud`, SSE4.1, and the baseline
`x86-64` target has SSE2; rebuilt for `x86-64-v2` the identical source
costs `210,103`. Two rewrites aimed at the loop's *shape* -- eight
accumulators to break the reduction's dependency chain, then constant
indices to hold them in registers -- each measured within `30`
instructions of the original, and the note recording that concluded the
ISA was the only lever left.

**That conclusion was wrong within the hour**, and how it was wrong is
the transferable part: two shape rewrites failing licensed only "these
two shapes do not help", never "no loop change helps" -- the *operator*
had not been on trial. The max was never wanted, because the answer is a
boolean, and an OR of comparisons reduces just as well while having an
SSE2 form: unsigned compare through signed `pcmpgtd`, both sides biased
by 2^31, and the bias free because toggling the top bit is adding 2^31
modulo 2^32, so it folds into the increment already applied -- `(v + 1)
^ 2^31` is `v + 0x8000_0001` in one instruction. Baseline cost falls to
`216,785` (`-36%`), which is what the SSE4.1 rebuild had bought, now had
without asking anything of whoever builds the crate. Counted, not
clocked: `0.8%` of a decode's instructions is below what the paired
harness resolves. The bias got the boundary test it needs -- values
either side of 2^31, where every prior case sat far below -- checked to
fail against a bias-less implementation before being trusted.

**Then the located excesses, worked in order.** Two more landed against
the same profile:

- `a2a1117` -- **the face fill was a copy written as lookups.** Without
  attribute seams a corner-table vertex index *is* a point index, and the
  map lays face `f`'s corners at `3f..3f + 3` in the order a face stores
  them, so `assign_points_to_corners` was reading a straight copy back
  through `vertex`/`vertex_after`/`vertex_before`: three bounds-checked
  `Option` lookups and two modular corner computations per face, for
  indices already known consecutive and already proved in range by the
  consistency scan two lines above. `51` instructions per face against
  upstream's `23`; as a zipped bulk copy it is **`6`**, a quarter of
  upstream's. Grid `15.67M -> 14.86M` (`-5.2%`); clocked grid s5 `-5.3%`
  and ribbon s5 `-7.4%`, both 4/4 pairs against a control inside `1%`.
- `fd717d6` -- **the opposite-corner write was bounded twice.**
  `set_opposite_corners` compared each corner against `num_corners()` and
  then indexed `opposite_corners`, which adds its own panic check: the
  count is the *other* map's length, equal by invariant but not visibly
  so, so nothing folds the pair. Bounding the write on the map it indexes
  leaves one check. Grid `14.86M -> 14.30M` (`-3.7%`), the whole function
  inlining into the symbol loop. All eight cells negative on the clock
  (`-0.4%` to `-3.3%`) but the control moved up to `4.8%` that run, so
  counted, not clocked.

**Encode was not worked on, and was checked rather than assumed.** One
change in these sessions reached an encode path: the Rust 1.98 lint
cleanup (`076f513`) rewrote a `chunks_exact(3)` inside
`compute_opposite_corners`, which is `45%` of a position-only encode, and
it was landed on the reasoning that the two forms are equivalent rather
than on a measurement. Isolated afterwards -- `28a5632` against HEAD is
exactly that one commit as far as encode is concerned -- four interleaved
rounds put it inside the noise: ribbon `-2.6%`/`-3.2%` at speeds 5 and 8
(3/4 pairs), grid and torus between `-1.3%` and `+0.7%`, against a
control moving `+-1.2%`. No regression on the corner-table path, no win
claimed. The standing encode matrix (five rounds, 60 iterations) is
`1.28-1.67x` ahead across grid, ribbon and torus at speeds 0/5/8; the
fan row reads `6.6-14.4x` and still measures upstream's `O(valence^2)`
fan table rather than anything about the port.

**Where the round leaves the decode matrix.** Full sweep, System
allocator, five rounds of 120 iterations, medians with per-cell spread;
two independent sweeps (30 and 120 iterations) agreed on every cell to
within `0.02x`, which is what makes the noisier cells readable at all.
Ratios are C++/Rust, so **above `1.00x` is the port ahead**:

| payload | speed 0 | speed 5 | speed 8 |
| --- | ---: | ---: | ---: |
| grid | `0.98x` | `1.06x` | `1.05x` |
| ribbon | `0.97x` | `1.08x` | `1.08x` |
| torus | `1.06x` | `0.98x` | `1.00x` |
| fan | `1.00x` | `1.14x` | `1.14x` |

Against the same twelve cells at the start of these sessions --
`0.92/0.98/0.87/1.00` at speed 5, `0.91/0.95/0.90/0.94` at speed 8,
`0.92/0.88/1.00/0.90` at speed 0 -- **every cell improved**, and ten of
twelve now sit at or above parity. The two below (`grid` and `ribbon` at
speed 0, both `0.97-0.98x`) are within their own spread of `1.00x`.
Spreads were `2-5%` on the torus and fan cells and `13-25%` on grid and
ribbon speed 0/5, so the fan and torus rows are resolved and the grid and
ribbon rows are indicative; the agreement between the two sweeps is doing
the work there, not either sweep alone.

**Where the round leaves the grid:** `17.24M -> 14.30M` instructions,
**`-17%`**, against C++'s `~10.24M` of decode -- the instruction ratio
down from `1.53x` to `1.39x`. Still open, by size of the excess: the
symbol loop itself (`3.19M` now that two helpers inline into it, against
C++'s `2.25M`), `decode_raw_symbols` (`1.26M` against `620K` -- closed by
the round after next),
`try_grow_to_face` even after its fix (`1.08M` against `Reset`'s `271K`,
still `60` instructions a face for a twelve-byte extend), and
`mark_vert_not_hole` (`390K` against nothing separable on the C++ side).

### The Release Profile Nobody Had Set

Twenty rounds of loop work ran on cargo's release defaults. `crates/Cargo.toml`
carried per-package `dev`/`test` overrides and **no `[profile.release]` section
at all**, so every figure in every table above was taken at `codegen-units =
16` with LTO off -- sixteen units inside `draco-core` itself, inlining
inhibited across the boundaries between them.

Four configurations, each the full matrix at `ITERS=120`, five rounds, System
allocator, C++ and Rust interleaved in one process. The C++ column is the
control and it is a real one here: the reference is a prebuilt library that no
rustc dial can touch. It moved `3-4%` between the default and `cu=1` runs --
machine drift over the afternoon, which is exactly why only the same-run ratios
below are quoted.

Decode, C++/Rust, above `1.00x` is the port ahead:

| payload | speed | default | `cu=1` | `cu=1` + thin | `cu=1` + fat |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | 0 | `0.97x` | `1.00x` | `0.99x` | `0.97x` |
| grid | 5 | `1.04x` | `1.06x` | `1.06x` | **`1.10x`** |
| grid | 8 | `1.04x` | `1.05x` | `1.07x` | **`1.08x`** |
| ribbon | 0 | `0.95x` | `0.95x` | `0.98x` | **`1.03x`** |
| ribbon | 5 | `1.10x` | `1.16x` | `1.16x` | `1.16x` |
| ribbon | 8 | `1.11x` | `1.15x` | `1.18x` | `1.18x` |
| torus | 0 | `1.05x` | `1.08x` | `1.07x` | `1.07x` |
| torus | 5 | `0.97x` | `0.97x` | `0.98x` | `0.98x` |
| torus | 8 | `1.01x` | `1.01x` | `1.02x` | `1.02x` |
| fan | 0 | `0.99x` | `1.00x` | `1.01x` | `1.03x` |
| fan | 5 | `1.14x` | `1.16x` | `1.18x` | `1.17x` |
| fan | 8 | `1.15x` | `1.14x` | `1.16x` | `1.15x` |

Eleven of twelve cells move up from the default and the twelfth is grid speed
0, whose spread is `18-21%` in every run and which resolves nothing either way.
Individually most of these cells sit inside their own spread; what makes the
direction evidence is that they all lean the same way while the control's own
movement is scattered in sign across them.

**The encode side is where the two dials stop being interchangeable.** Same
matrix, encode:

| payload | speed | default | `cu=1` | `cu=1` + thin | `cu=1` + fat |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | 0 | `1.67x` | `1.59x` | `1.57x` | `1.61x` |
| grid | 5 | `1.40x` | `1.38x` | `1.43x` | **`1.48x`** |
| grid | 8 | `1.39x` | `1.35x` | `1.41x` | **`1.42x`** |
| ribbon | 0 | `1.58x` | `1.44x` | `1.44x` | `1.54x` |
| ribbon | 5 | `1.24x` | `1.24x` | `1.27x` | **`1.33x`** |
| ribbon | 8 | `1.29x` | `1.23x` | `1.29x` | **`1.30x`** |
| torus | 0 | `1.63x` | `1.55x` | `1.53x` | `1.58x` |
| torus | 5 | `1.36x` | `1.36x` | `1.37x` | **`1.39x`** |
| torus | 8 | `1.35x` | `1.33x` | `1.37x` | **`1.38x`** |

`codegen-units = 1` on its own **costs `5-7%` on the speed-0 encode path** --
Rust's own microseconds, not the ratio: grid `3743 -> 3926`, ribbon
`4767 -> 5124`, torus `4483 -> 4705`, one direction on all three. Thin LTO
leaves that standing (`3926 / 5079 / 4711`); full LTO pays most of it back
(`3878 / 4717 / 4635`) while being the best configuration of the four on
every other cell in both tables. So the pair lands together and neither dial
is separable from the other -- the comment in `crates/Cargo.toml` says so, and
anything measured under this profile has to be re-measured if either moves.

**What this does not say.** For a shipped library the consumer picks their own
profile, so this is what our binaries and benchmarks get, nothing more. And it
retroactively lowers every absolute Rust figure recorded above by a few
percent; the C++ ratios in those older tables were taken against the default
profile and are correspondingly conservative rather than wrong.


### The Raw Symbol Run, Decoded Against Hoisted Tables

`decode_raw_symbols` was the largest single-function gap the callgrind round
left located and unopened: `1,259,407` instructions against
`DecodeRawSymbolsInternal<RAnsSymbolDecoder<3>>`'s `620,403` on the same input
for the same output. Reading the two loops side by side, the algorithm is the
same one and the difference is entirely what surrounds it.

C++'s `rans_read` (`ans.h:462`) is nine operations with no branch outside the
renormalisation loop. Ours called a per-symbol `try_decode_symbol` that, every
symbol, reloaded `self.lut`, `self.probability_table`, the input slice and the
coder state, and then re-proved what the probability table had proved once when
it was built: `lut.get(rem)`, `probability_table.get(id)`, and
`checked_mul` / `checked_sub` / `checked_add`. Five branches a symbol against
none, plus a `num_symbols <= 1` test that cannot change inside a run.

`RAnsSymbolDecoder::decode_run` decodes a whole chunk in one call. The tables,
the input and the state become locals for the length of the run, and the two
indices are made in-bounds by construction rather than by check:

- the LUT is sliced to `rans_precision`, so the masked remainder -- `state &
  (precision - 1)` -- cannot leave it;
- the probability table is padded to a power of two at build time and the
  symbol id masked with `len - 1`. The padding entries carry zero probability
  and cover no LUT slot, so reaching one would mean the LUT came from
  somewhere other than the loop that builds it.

No `unsafe`, and no check removed on the strength of an argument about input --
both bounds now follow from the shape of the collection being indexed, which is
the form this document has preferred since the corner-table rounds. The
arithmetic wraps under a bound `decode_table`'s own acceptance criteria
establish: `state` stays below `l_rans_base * 256`, so `quo * prob` is under
`2^30`, and `rem` always lands inside the slot owned by its own symbol, so
`rem - cum_prob` is an offset within that symbol's range.

Counted, one decode per payload at speed 5, callgrind, base and head built in
separate trees and the base reproducing its own earlier figure to `18`
instructions in `13.5M`:

| payload | `decode_symbols` | | whole decode | |
| --- | ---: | ---: | ---: | ---: |
| grid | `1,194,962 -> 746,546` | **`-37.5%`** | `13,564,620 -> 13,244,173` | `-2.4%` |
| ribbon | `2,337,508 -> 1,400,303` | **`-40.1%`** | `20,341,992 -> 19,638,418` | `-3.5%` |
| torus | `1,293,422 -> 852,533` | **`-34.1%`** | `13,561,229 -> 13,244,740` | `-2.3%` |
| fan | `1,411,700 -> 996,839` | **`-29.4%`** | `13,025,272 -> 12,705,591` | `-2.5%` |

Against C++'s `620,403` the grid's stage goes from `2.03x` to `1.20x`, and it
stops being the decoder's largest located excess.

**The clock was consulted and did not resolve it, which was the prediction.**
At this document's measured conversion rate -- the port runs `~1.4x` the
reference's instructions at `~1.1x` its time, so instructions are worth about
half their face value here -- `-2.4%` of instructions is `~1.2%` of time,
under the `2-25%` spread the decode matrix carries. The full matrix after the
change scatters in sign against the run before it. Reported on the counted
rung: the work came off, and whether it was costing time is not something this
bench can say.


### Encode, Split By Stage At Last -- And The Gap Is Quantization

The decode side has had a callgrind driver per platform since the round above;
the encode side never did, so no stage of it had ever been compared against the
reference's. `examples/encode_drc.rs` and `cpp/encode_drc.cpp` are that pair,
built to the same shape as the decode ones: parse outside the loop, encode
inside, no harness on either side.

Encode has no encoded input to share, so each side reads the same `.obj`
through its own parser. **The byte count each driver prints is what makes the
comparison legitimate** -- all four seeded payloads agree to the byte at
speed 5 (`10826`, `10564`, `17943`, `31363`), which is only possible if both
sides were handed the same mesh under the same options. Run that check before
reading any figure below. Two mechanics worth keeping: a statically linked
Draco registers no file reader, so `DecodeFromFile` fails with "Unable to read
input file" on a perfectly good `.obj` and the C++ driver reads the bytes
itself; and the parse is charged to whichever side ran it, so **totals are
taken as the difference between an `iters=1` and an `iters=0` run** rather than
from the program total. That subtraction also removes the dynamic linker, and
it is exact -- callgrind counts.

**The headline is that encode is not where the port is behind.** One encode of
the seeded grid at speed 5: C++ `31,807,826` instructions, Rust `35,515,390` --
`1.12x`, against decode's `1.4x` before this session's rounds. And the excess
was not spread across the encoder. Differencing the per-function annotations
between the two runs:

| stage | C++ | Rust |
| --- | ---: | ---: |
| corner table (`BreakNonManifoldEdges`, `ComputeOppositeCorners`, `ComputeVertexCorners`, `IsDegenerated`, `Init`) | `16.27M` | mostly inlined into one `14.66M` blob |
| attribute quantization (parameters, portable attribute, bounds) | `1.47M` | **`4.92M`** |
| symbol encoding | `1.18M` | `1.52M` |

The corner table is the largest block on both sides and the two are within
reach of each other. The quantization block is `3.3x`, and its `3.45M` of
excess is **93% of the whole `3.71M` encode gap**. Everything else nets out.

Per-line attribution said what the excess was, and it was not arithmetic:

- **`compute_parameters` ran twice per encode.** `build_encoded_mesh_info`
  reports a position attribute's bounds as the decoder will see them, and to
  get the quantization parameters for that round trip it built a second
  `AttributeQuantizationTransform` from scratch -- a full min/max sweep of
  every value, for parameters the encode had computed and dropped minutes of
  instructions earlier. The encoder now records them beside the prediction
  choices, for exactly the reason those are recorded, and reuses them; the
  recompute stays as the fallback for an attribute quantized by a path that
  did not record one. The reuse is pinned by
  `valence_edgebreaker_encoded_mesh_info_matches_decoded_mesh`: feeding it a
  transform built at the wrong bit depth fails it, and forcing the fallback
  does not, which is the pair of probes that says the test covers the branch
  rather than the outcome.
- **`floorf` cost `606,736` instructions and the reference pays none.**
  `f32::floor` is a call into libm on a baseline x86-64 target -- the
  instruction that would inline it is SSE4.1, which the default target does not
  assume -- and `quantize_float` runs it once per component of every value. The
  cast to `i32` truncates toward zero, which already is the floor for the
  non-negative values quantization produces, and one comparison covers the
  rest. `quantize_float_matches_floor` pins it against `f32::floor` across the
  range, past `2^24` where an `f32` is integral, and at both saturating ends;
  dropping the correction fails it on `-0.50000006`.

Counted, one encode per payload at speed 5, `iters=1` minus `iters=0`:

| payload | before | reuse | + open-coded floor | | C++ |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | `35,515,390` | `34,937,677` | `34,096,251` | **`-4.0%`** | `31,807,826` |
| ribbon | `54,108,205` | `52,786,922` | `51,375,397` | **`-5.0%`** | `43,987,188` |
| torus | `35,091,691` | `34,475,513` | `33,659,445` | **`-4.1%`** | `31,492,536` |
| fan | `32,999,785` | `32,458,951` | `31,765,698` | **`-3.7%`** | `382,563,230` |

The grid's instruction ratio goes from `1.12x` to `1.07x`. The fan's C++ column
is the `O(valence^2)` corner-table stage this document has warned about since
the fan round -- `382M` against our `32M` -- and is quoted only to show it is
still there.

Two build-identity notes, because both are floors on this comparison. The base
figures for ribbon, torus and fan were taken from a worktree build; the same
source built in the main tree read `35,515,390` against the worktree's
`35,574,919` on the grid, so **`0.17%` is this comparison's cross-tree term**
and the deltas above clear it by an order of magnitude. And the encode matrix
after both changes leans up on the speed-8 cells (grid `1.42x -> 1.47x`, ribbon
`1.30x -> 1.35x`, torus `1.38x -> 1.41x`) while speed 0 and 5 scatter -- read
as counted, not clocked.

**And then the third excess, which was the fast path not being taken at all.**
With the floor folded in, `transform_attribute` still cost `2,322,620` against
`GeneratePortableAttribute`'s `977K` -- `252` instructions per point to read
three floats, subtract, quantize and write three `u32`s. The arithmetic said
that could not be the loop's own work, and it was not: the fast path next to
the generic one requires an identity point map, which **a mesh encode never
has**, so every mesh takes the generic path. That path re-derived both byte
offsets and re-proved both bounds for every component, after a check that had
already covered the whole entry.

A point's components are contiguous on both sides. Taking one slice per side
and walking them in step leaves the loop with no offset arithmetic and no bound
inside it: `2,322,620 -> 857,263`, **`-63%`**, which puts the port *under* the
reference on this stage. (`as_chunks::<4>` and `chunks_exact(4)` compile to the
same `857,263` -- the clippy-preferred form was taken for the lint, not the
count.)

A line-attribution caution worth carrying, because it nearly sent this
elsewhere: `callgrind_annotate` blamed `1.29M` of the loop on
`core/src/num/uint_macros.rs`, which reads as "checked arithmetic is the
problem". It is an inline-line-table artifact -- the same `1.29M` appears with
LTO off, on two lines that are `unchecked_add` and `checked_sub` bodies, at
`80` and `54` instructions per point. No integer helper costs that. When a
per-line figure implies a helper is doing dozens of instructions, it is the
loop body wearing the helper's line number, and the file-level self counts
(`165K` here) are the ones to trust.

**This one the clock resolves.** Encode matrix, `ITERS=120`, five rounds,
against the run taken before these three changes and with the C++ column as the
control (it moved `+1%` across the pair, in the opposite direction to the
effect):

| payload | speed | before | after | Rust us |
| --- | ---: | ---: | ---: | --- |
| grid | 5 | `1.48x` | `1.55x` | `1337 -> 1292` |
| grid | 8 | `1.42x` | `1.55x` | `1298 -> 1196` |
| ribbon | 5 | `1.33x` | `1.41x` | `2021 -> 1918` |
| ribbon | 8 | `1.30x` | `1.44x` | `1951 -> 1787` |
| torus | 5 | `1.39x` | `1.43x` | `1645 -> 1606` |
| torus | 8 | `1.38x` | `1.46x` | `1556 -> 1481` |

All nine cells including speed 0 moved up; the three speed-0 cells by
`0.01-0.03x`, which is inside their spread and is reported as direction only.

Where the encode stands after the round, one encode at speed 5:

| payload | before | after | | C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `35,515,390` | `32,640,828` | **`-8.1%`** | `31,807,826` |
| ribbon | `54,108,205` | `48,266,454` | **`-10.8%`** | `43,987,188` |
| torus | `35,091,691` | `32,217,960` | **`-8.2%`** | `31,492,536` |
| fan | `32,999,785` | `30,421,442` | **`-7.8%`** | `382,563,230` |

The grid's instruction ratio is `1.026x` and the torus's `1.023x`, from
`1.12x`. The ribbon is the one still carrying a real excess at `1.10x`.

**What this retargets -- after a denominator that was wrong.** The obvious
next target read as `compute_vertex_corners`, `3.86M` against
`ComputeVertexCorners`'s `2.71M`, `1.42x`. It is not a target: C++ keeps
`IsDegenerated` as a separate function and the port inlines it, so the
comparable figures are `3.86M` against `2.71M + 2.45M = 5.16M` on the grid and
`4.65M` against `5.70M` on the ribbon. **The port is `25-35%` ahead there.**
Group by what each side does, not by what each side named.

The corner table is the largest thing in the encoder on both sides, and the
port's version of it is inlined into a single `14.66M` symbol against C++'s
five named functions. Splitting that blob is a prerequisite for comparing them
at all.

### The Ribbon's Encode Excess, Accounted For -- Including Two Nulls

After the quantization round three of the four payloads sat within `2.6%` of
C++ on instructions and the ribbon did not, at `1.10x` (`48.27M` against
`43.99M`). Grouping both sides' full function lists by *what the work is*
rather than by what each side named it accounts for the whole `4.28M`:

| group | C++ | Rust | |
| --- | ---: | ---: | --- |
| corner table + connectivity encode | `24.92M` | `25.96M` | `1.04x` |
| attribute traversal | `4.73M` | `5.00M` | `1.06x` |
| attribute values + symbols | `8.75M` | `9.76M` | `1.12x` |
| quantization | `3.10M` | `2.73M` | **`0.88x`** |
| `position_bounds_from_attribute` | **`0`** | `1.13M` | no counterpart |
| memset / memcpy | `2.32M` | `2.87M` | `1.24x` |
| driver | `0.12M` | `0.35M` | |

The two rows had to be merged at the top because the port inlines its
corner-table construction into `encode_geometry_data` along with the
connectivity encode, where C++ names nine functions across the two. Summed,
they are `1.04x` apart and neither is the ribbon's problem.

**The corner-table row is where a target evaporated.** `compute_vertex_corners`
at `4.65M` against `ComputeVertexCorners`'s `3.06M` reads as `1.52x` behind and
was written down that way. It is wrong: C++ keeps `IsDegenerated` as its own
function and the port inlines it, so the comparison is `4.65M` against
`3.06M + 2.65M = 5.70M` -- the port is `18%` **ahead**. On the grid it is
`3.86M` against `5.16M`, `25%` ahead. The lesson is the one this document keeps
relearning: a ratio between two symbols is only a ratio between two *stages* if
both sides drew the boundary in the same place.

**What did land: `compute_parameters`, `-31%`.** The min/max sweep checked an
offset and re-sliced the buffer once per component. The entry is contiguous, so
one check covers it and the four-byte chunks walk in step with the accumulators
-- the same rewrite that took `transform_attribute` down `63%` in the round
above. Ribbon `1,333,140 -> 914,826`, which puts it under the reference's
`1,041,293`. Whole encode: ribbon `-0.9%`, grid `-0.6%`, torus `-0.5%`, fan
`-0.6%`.

**And two nulls on `position_bounds_from_attribute`, which is the largest
single item the reference does not pay at all.** It costs `1.13M` on the
ribbon -- `58` instructions per point to read three floats and fold six
extremes -- and `build_encoded_mesh_info` exists to report metadata the encoded
bytes do not depend on. Per-line attribution put `681K` of that `1.13M` in
`core/src/num/f32.rs`, which is `f32::min` and `f32::max`: they carry IEEE NaN
semantics and do not compile to one instruction.

Both obvious readings of that were wrong:

- **Replacing the folds with `if value < min[c]`** -- same result, since a NaN
  loses to the accumulator either way -- measured **`1,128,742 -> 1,235,704`,
  `+9%`**, and the whole encode with it. The branch form is worse than the
  NaN-correct fold, not better.
- **Hoisting the accumulators out of the arrays into named locals**, on the
  theory that the subscript made them memory, measured `1,128,742` -- *the same
  number to the instruction*. They were already in registers.

The same rewrite that worked twice next door -- slicing the entry once instead
of indexing per component -- also measured exactly zero here, `1,128,742`
before and after. Three attempts, three refusals, one function: the cost is
the fold itself, and it is only removable by not doing the work.

So the remaining lever on this function is structural, not local: **do not
compute it.** `encoded_mesh_info` is derived, not encoded, and one of its two
sweeps is already gone (the round above). Making the rest lazy needs an API
decision -- `encoded_mesh_info()` takes `&self` today and the computation needs
`&mut self` -- which is a design question, not a performance one.

Where the encode stands, one encode at speed 5, against the session's start:

| payload | session start | now | | C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `35,515,390` | `32,447,174` | **`-8.6%`** | `31,807,826` |
| ribbon | `54,108,205` | `47,818,380` | **`-11.6%`** | `43,987,188` |
| torus | `35,091,691` | `32,061,093` | **`-8.6%`** | `31,492,536` |
| fan | `32,999,785` | `30,224,392` | **`-8.4%`** | `382,563,230` |

Grid `1.020x`, torus `1.018x`, ribbon `1.087x`.

### The Work Only One Side Did

The round above found `position_bounds_from_attribute` -- `1.13M` instructions
on the ribbon, `58` per point, against a reference that computes no such thing
-- and refuted three local rewrites of it. The remaining lever was structural
and it was blocked on an API question this document had been carrying under
"Decisions, not measurements" for several rounds: whether
`build_encoded_mesh_info` should keep running on every encode.

It should not. Nothing in the bitstream depends on it: it sweeps every position
for its bounds, copies the encoded point order once per attribute, and walks
each attribute's connectivity, all to describe an encode that has already
happened. `encoded_mesh_info` is now derived on the first call and cached.

**Whose cost this removes, exactly.** Both in-repo consumers --
`draco-gltf`'s compression path and the wasm exporter -- want the description
and ask for it immediately, so for them the total work is unchanged and only
its location moved. What the round removes is the cost for callers who never
ask: a plain compress, a CLI, and the encode benchmark. That last one is why
the figures below move at all, and it is legitimate for the comparison
precisely because `EncodeMeshToBuffer` produces no equivalent -- the two sides
are now doing the same job.

**The architecture, and the three that lost.** Four shapes were weighed:
lazily on a `&mut self` accessor (built first, and landed briefly); lazily
behind `&self` and a `OnceLock`; eagerly behind an encoder option the way
`store_number_of_encoded_faces` already is; and a second entry point,
`encode_with_info`, that derives the description in the call that wants it and
returns it by value.

The last one won, and the reason is that the other three each keep the work
hidden behind something that does not look like work. A lazy accessor puts
three costs on what reads as a query: it needs `&mut self`, so it cannot be
called through a shared reference or from two threads; the encoder must keep
every piece of derived state alive until someone asks; and the failure
surfaces away from the call that caused it, or never. `OnceLock` fixes the
first and needs the active-connectivity caches -- which the build writes and
never reads -- extracted into a pure function first, while keeping the other
two. The option flag keeps the API but forces a default that is either the old
cost for everyone or a silently absent description for anyone who did not know
about the flag.

`encode_with_info` has one real loss against the lazy forms: a caller who
decides afterwards that it wants the description has to encode again. No such
caller exists here, and the shape says what it costs at the point where the
cost is incurred.

Counted, one encode at speed 5:

| payload | before | after | | C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `32,447,174` | `31,792,057` | `-2.0%` | `31,807,826` |
| ribbon | `47,818,380` | `46,577,566` | `-2.6%` | `43,987,188` |
| torus | `32,061,093` | `31,473,845` | `-1.8%` | `31,492,536` |
| fan | `30,224,392` | `29,674,037` | `-1.8%` | `382,563,230` |

More than the fold alone, as expected -- the point-order copies and the
per-attribute connectivity walks went with it.

**Where the encode ends up.** Against the session's start, before the release
profile and the four quantization rounds:

| payload | session start | now | | vs C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `35,515,390` | `31,792,057` | **`-10.5%`** | **`0.9995x`** |
| ribbon | `54,108,205` | `46,577,566` | **`-13.9%`** | `1.059x` |
| torus | `35,091,691` | `31,473,845` | **`-10.3%`** | **`0.999x`** |
| fan | `32,999,785` | `29,674,037` | **`-10.1%`** | -- |

**Clocked too**, encode matrix, `ITERS=120`, five rounds, against the run taken
before the release profile and all four quantization rounds -- the C++ column
moved under `1%` across the pair:

| payload | speed 5 | speed 8 |
| --- | --- | --- |
| grid | `1.48x -> 1.55x` | `1.42x -> 1.58x` |
| ribbon | `1.33x -> 1.45x` | `1.30x -> 1.48x` |
| torus | `1.39x -> 1.48x` | `1.38x -> 1.50x` |

Speed 0 moved `+0.01` to `+0.06x` and is inside its spread on two of three
payloads.

The grid and the torus are at instruction parity with the reference -- the grid
by a margin too thin to call a lead, `15,769` instructions in `31.8M`. The
ribbon is the one still carrying a gap, and after this round it is `2.59M`
rather than `4.28M`, spread across attribute values and symbols (`+1.0M`),
memset and memcpy (`+0.55M`), the corner table and connectivity together
(`+1.0M`), and the driver (`+0.23M`). Nothing in that list is a block; the next
thing worth doing on the encoder is splitting `encode_geometry_data`, because
until that blob has names the `+1.0M` in it cannot be attributed to anything.

### The Step That Was Rederived Every Face

With the encoder at parity the decoder is where located waste was left, so its
stage split was re-taken under the current profile, both sides, one decode,
`iters=1` minus `iters=0` -- the same subtraction the encode drivers use, which
removes the file read and the dynamic linker exactly rather than approximately.

Grid at speed 5: C++ `9,715,274` instructions, Rust `12,943,983`, `1.33x` --
down from `1.39x` before this session's raw-symbol round and the release
profile. Grouped by work rather than by symbol:

| group | C++ | Rust | |
| --- | ---: | ---: | --- |
| connectivity | `3.73M` | `5.59M` | **`1.50x`** |
| attributes | `5.66M` | `5.87M` | `1.04x` |
| memset / memcpy | `0.29M` | `0.67M` | `2.3x` |

A fourth row read `decode_drc::main`, `790K` against nothing on the C++ side,
and it is not the driver: under full LTO the decoder inlines into `main`, and
the per-file breakdown shows `354K` of it in `decoder_buffer.rs` and `209K` in
`mesh_edgebreaker_decoder.rs`. **Symbol names are not stages** -- the third
time this session that a promising row turned out to be a naming artifact, and
the second time in the same direction as `compute_vertex_corners`.

**Inside connectivity, the largest single excess was the corner table's
growth**: `try_grow_to_face`, `1,064,950` instructions against
`CornerTable::Reset`'s `270,869`. That gap is structural and was documented as
such -- upstream fills both tables once from the declared face count, which
this crate's allocation rule forbids, so growth happens a face at a time and
the table's length is what bounds the writes into it. An earlier round had
already taken this from `130` instructions a face to `59` with a fast path.

The remaining `59` split, per face, as: `7` for the checked multiply that turns
a face index into a corner count, `6` for the two comparisons that recognise
the fast path, `10` for the length-and-capacity checks, and the rest for the
`24` bytes actually written. **The first `13` are a step being rederived.** The
symbol loop takes one step and always the same one -- one face onto the end of
a table it is the only grower of, starting empty -- so the face index it passes
is information the table already has.

`try_push_face` makes the step the signature instead of an argument. What
remains is what genuinely cannot be assumed: that the two tables are in step,
and that both have room. `try_grow_to_face` stays for any caller whose step is
something else, and both now share one growth policy.

The measured effect is four times the `13` instructions removed, because the
function became small enough to inline into the symbol loop and the length
reads then folded across it:

| payload | before | after | | C++ counterpart |
| --- | ---: | ---: | ---: | ---: |
| grid, growth alone | `1,064,950` | `~316,000` | **`-70%`** | `270,869` |
| grid, whole decode | `12,943,983` | `12,194,811` | **`-5.8%`** | `9,715,274` |
| ribbon | `19,338,380` | `18,521,144` | **`-4.2%`** | `16,067,493` |
| torus | `12,944,706` | `12,204,032` | **`-5.7%`** | `9,742,853` |
| fan | `12,405,437` | `11,708,148` | **`-5.6%`** | `9,491,347` |

Growth is now `17.5` instructions a face against upstream's `15` -- a stage
that was `3.9x` behind is at parity, without touching the rule that put it
there. The `~316,000` is read as an increase in `reconstruct_mesh`, which is
where it went when it inlined; `try_push_face` has no symbol of its own.

**Clocked, and this one the clock resolves.** Decode matrix, `ITERS=120`, five
rounds, System allocator, against the run taken after the raw-symbol round:

| payload | speed 0 | speed 5 | speed 8 |
| --- | --- | --- | --- |
| grid | `0.99x -> 1.01x` | `1.07x -> 1.17x` | `1.06x -> 1.16x` |
| ribbon | `0.98x -> 1.00x` | `1.16x -> 1.21x` | `1.17x -> 1.22x` |
| torus | `1.07x -> 1.08x` | `0.98x -> 1.04x` | `1.01x -> 1.08x` |
| fan | `1.03x -> 1.06x` | `1.16x -> 1.22x` | `1.16x -> 1.23x` |

All twelve cells moved up and **all twelve are now at or above `1.00x`**, which
has not been true before. The port's own microseconds fell `3-8%` on the eight
resolved cells while the reference's column moved under `1%`; the four speed-0
cells carry `20-28%` spreads and are direction only. Point and face counts are
compared against the C++ decode in every cell, which is what says the faster
table is still the same table.

### One Table That Wanted A Push, And Three That Did Not

`mark_vert_not_hole` was the last named decode excess with no separable C++
counterpart: `390K` instructions, `8,836` calls, **`42` instructions a call**
for what reads as two comparisons and a write. Two comparisons and a write are
not `42`, so the first move was the obvious one -- reach the entry through
`get_mut` so the common path has one bounds check rather than a length test
with the indexing's own check standing behind it.

**That was worth `17,765` instructions, `0.15%` of a decode.** Nearly nothing,
and the reason is in the per-file split of the function: `133K` of its `372K`
sat in `raw_vec`, `vec` and `ptr` -- the growth path, not the write. The arm
that reads as cold is taken constantly, because a vertex is discovered *here*
before it is anywhere else, so the table reaches its end once per vertex.
`resize(index + 1, true)` reaches that end through `extend_with`'s
element-at-a-time loop and its set-length-on-drop guard, to fill a `true` that
the next line overwrites with `false`.

Resizing to the gap and pushing the vertex -- the gap is what `resize` is for,
the vertex is a push -- takes the function from `371,935` to `292,605`,
**`-21%`**. Whole decode: grid `-0.8%` including the bounds check, torus
`-0.8%`, fan `-0.2%`. The ribbon never reaches this arm and does not move by a
single instruction, which is a useful reminder that a payload can be blind to a
change entirely.

**And then the same rewrite lost on the three other one-at-a-time growers.**
`CornerTable::set_left_most_corner` -- documented as growing one vertex at a
time from five symbol arms, so the obvious next candidate -- and
`on_vertex_created` in both traversal decoders take the identical
`resize(idx + 1, fill)` shape. Applied to all three:

| payload | before | after |
| --- | ---: | ---: |
| grid | `12,096,135` | `12,105,162` |
| ribbon | `18,521,144` | `18,540,603` |
| torus | `12,108,651` | `12,116,496` |
| fan | `11,682,901` | `11,691,302` |

Eight to nineteen thousand instructions **worse**, on every payload, in the
same direction. Reverted.

The pair is the finding, not either half. `resize(n + 1)` versus `resize(n)`
plus `push` is not a rule about `Vec`; on the one site it won it won by `21%`
and on three others it lost, and nothing in the source distinguishes them --
the sites differ only in what the surrounding code already proved about the
index, which is a property of the caller and the optimizer, not of the shape.
A shape that measured well once is a hypothesis at the next site, and the
measurement is cheaper than the argument: four payloads, six minutes, one
answer.

### Reading The Decode By File, Which Inlining Cannot Merge Away

Three targets this session turned out to be naming artifacts, so the next
reading was taken a different way: **self cost per source file** rather than
per function. A function name says which symbol swallowed a callee -- under
full LTO a whole decoder appears inside `main` -- but the file an instruction
came from is recorded per line and cannot be merged.
`tools/callgrind_by_file.py` is that view, and `tools/callgrind_by_function.py`
splits one file back out by the functions it was inlined into.

The grid at speed 5, `12,096,135` instructions against upstream's `9,715,274`:

| file | | |
| --- | ---: | --- |
| `src/corner_table.rs` | `1,504,248` | table access |
| `src/mesh_decoder.rs` | `1,217,964` | |
| **`slice/index.rs`** | **`1,094,101`** | bounds checks |
| libc (`memset`, `memcpy`) | `1,045,192` | against C++'s `285,642` |
| `src/edgebreaker_connectivity_decoder.rs` | `678,274` | |
| **`vec/mod.rs` + `raw_vec/mod.rs`** | **`985,172`** | growth |
| `src/rans_symbol_decoder.rs` | `573,834` | |
| **`num/uint_macros.rs`** | **`446,352`** | integer helpers |
| `src/option.rs` + `iter/range.rs` + `src/cmp.rs` + `adapters/zip.rs` | `1,213,036` | |

**A quarter of the decode is standard-library glue**, and none of it has a name
in this crate. That is the shape of the remaining gap, and it is worth knowing
before spending another round looking for a slow algorithm.

Three readings came out of it, in descending order of what they were worth.

**Dequantization, `-49%`.** `num/uint_macros.rs` concentrated `387,086`
instructions inside `inverse_transform_attribute`, which was `811,179` against
`InverseTransformAttribute`'s `640,594`. The cause was the same one the encoder
had two rounds earlier: a tightly-packed fast path written as four
hand-unrolled arms, one per component count, each reading the source a byte at
a time -- twelve indexed reads and three range-checked writes for a
three-component point, on top of an offset multiplied out per entry. Both sides
are tight by the guard above and the two length checks already cover every
access, so an entry is a chunk and a component is four bytes of it. One loop
replaces the four arms, and it widens the fast path, which stopped at four
components for no reason the arms explained.

`811,179 -> 414,911`, which puts the stage at `0.65x` of the reference from
`1.27x`. Whole decode: grid `-3.3%`, ribbon `-4.5%`, torus `-3.2%`, fan
`-3.1%`.

**The bounds checks are not removable by hand, which is the round's real
finding.** `slice/index.rs` at `1,094,101` is `9%` of the decode against a
reference that pays none, and its largest concentration -- `470,592` inside
`reconstruct_mesh` -- looked like the biggest single structural difference
left. The mapping loop underneath it tested a length and then indexed, three
times per corner, and read the same `v_map` entry twice: seven questions where
two are needed. Reaching each entry through `get` instead was worth **`18,050`
instructions, one per face, `0.15%`.**

LLVM had already folded the duplicate checks. What `slice/index.rs` costs is
not a tax waiting to be removed by rewriting test-then-index into `get`; it is
address computation plus the checks the optimizer kept because it could not
prove them redundant. The three earlier nulls on bounds-check elision recorded
in this document were not bad luck. **The productive form is the one the two
wins above took: restructure so the check is unnecessary by construction --
slice once, walk chunks, let the iterator carry the bound -- not remove the
check by hand.**

**And `next_in_face` is not a target.** The single most expensive line in
`corner_table.rs` is `if !corner.wrapping_add(1).is_multiple_of(3)` at
`315,776`, with its mirror at `111,122` -- a modulo by three on the hottest
path in the decoder, which reads like an obvious win. Upstream's `Next` is
`LocalIndex(++corner) ? corner : corner - 3` and `LocalIndex` is
`corner.value() % 3`. It is the same arithmetic. The line is expensive because
it is executed constantly, not because it is doing anything the reference
avoids, and C++'s copy of it is inlined into callers where no line shows it.

Where the decode stands, one decode at speed 5:

| payload | before this session | now | | C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `13,564,638` | `11,681,817` | **`-13.9%`** | `9,715,274` |
| ribbon | -- | `17,664,926` | | `16,067,493` |
| torus | -- | `11,706,956` | | `9,742,853` |
| fan | -- | `11,304,790` | | `9,491,347` |

Clocked, `ITERS=120`, five rounds, against the run before the dequantization
change, C++ column steady:

| payload | speed 0 | speed 5 | speed 8 |
| --- | --- | --- | --- |
| grid | `1.01x -> 1.03x` | `1.17x -> 1.19x` | `1.16x -> 1.20x` |
| ribbon | `1.00x -> 1.03x` | `1.21x -> 1.24x` | `1.22x -> 1.27x` |
| torus | `1.08x -> 1.10x` | `1.04x -> 1.06x` | `1.08x -> 1.10x` |
| fan | `1.06x` | `1.22x -> 1.24x` | `1.23x -> 1.22x` |

**The two metrics disagree in direction, and dividing one by the other is a
mistake this document made and is retracting.** The instruction counts come
from WSL, where the reference is a `gcc -O2` build; the matrix's clock comes
from Windows, where it is an MSVC build. They are two different references, so
`1.20x` instructions over `0.83x` time is not an IPC ratio of anything -- it is
two comparisons divided by each other.

Measured properly, on one platform, with the same two binaries the instruction
counts were taken from -- `300` decodes a run, eleven interleaved rounds after
a warm-up, spreads `5.5%` and `2.5%`:

| | min | median | max |
| --- | ---: | ---: | ---: |
| Rust | `581` us | `592` us | `613` us |
| C++ (gcc `-O2`) | `642` us | `651` us | `658` us |

**`1.10x` in time while executing `1.20x` the instructions**, both ways of
measuring it agreeing to `0.005`. So the effect is real and it is about `1.3x`
in instructions per cycle -- not `1.45x`, and against a gcc reference rather
than the MSVC one the matrix rows are quoted against. **A ratio in this
document is a ratio against a particular build of upstream; say which.**

And the mechanism is not that our instructions are cheaper. Callgrind's cache
and branch simulation on the same pair says we execute more of everything:

| | Rust | C++ | |
| --- | ---: | ---: | ---: |
| instructions | `11,681,819` | `9,715,274` | `1.20x` |
| data reads | `3,334,563` | `2,145,417` | `1.55x` |
| data writes | `1,707,441` | `1,340,150` | `1.27x` |
| branches | `2,663,523` | `1,643,779` | `1.62x` |
| mispredicts | `28,421` | `14,816` | `1.92x` |
| D1 read misses | `54,674` | `39,697` | `1.38x` |

Nothing there says our work is cheaper per unit; there is simply more of it,
and we still finish first. What sets the time is the critical path, not the
count: a decoder is a chain of dependent loads -- a corner index fetched to
fetch another corner -- and the independent work around it, index arithmetic
and bounds checks included, issues in slots the chain leaves idle. Two
implementations of the same algorithm can differ in how much of their work is
on that chain, and these two do. The counters available here cannot decompose
it further, and the honest statement stops there.

### Both Sides Read By File, And The libc Row Retires

The by-file view only existed for one side: the pinned WSL reference was built
without debug info, so `callgrind_by_file.py` answered `?` for all of it. A
second build directory with `-O3 -DNDEBUG -g` fixes that and changes nothing
else -- one decode of the grid at speed 5 costs `9,715,278` instructions
against the stripped build's `9,715,274`, four apart on nine million, so the
debug info is provably not an optimization difference. **Both sides can now be
read by file, which is the reading that survives inlining, and it should be the
first thing a comparison reaches for.**

The first thing it retires is the largest of the standing decode leads.

**libc `memset`/`memcpy` at `1,045,192` against C++'s `285,642` is not a gap,
in two independent ways.**

First, the unit. Each of the four largest calls costs almost exactly one
instruction per byte: `110,610` for a `110,616`-byte fill, `36,879` for a
`36,872`-byte one. That is `rep stosb`/`rep movsb`, which valgrind counts once
per iteration -- per *byte* -- while the hardware retires it at tens of bytes a
cycle. **A byte moved by a `rep` string instruction reads as a whole
instruction here and costs about a thirtieth of one.** Every `memset` and
`memcpy` figure in this document is inflated by roughly that factor, and no
other row is.

Second, the comparison was against the wrong denominator. C++ reaches the same
work through code that is not libc and does not carry a libc name:
`bits/stl_uninitialized.h` at `245,010`, `bits/stl_construct.h` at `162,878`
and `bits/string_fortified.h` at `161,466` -- inlined fill, construct and
`memcpy_chk`. Counted properly the two sides are:

| | Rust | C++ |
| --- | ---: | ---: |
| `memset` | `465,619` | `285,642` |
| `memcpy` | `200,656` | `434` |
| inlined fill / construct / copy | -- | `569,354` |
| **total** | **`666,275`** | **`855,430`** |

**The port already moves fewer bytes than the reference.** The three largest
fills on our side are each a buffer zeroed and then written in full -- the
portable attribute's `try_init`, the dequantized target's `try_resize`, and
`decode_raw_symbols`' chunk `resize` -- and each is worth about `4` instructions
per element in this metric and about an eighth of one in time. They are not
worth a round.

This settles the `vec`/`raw_vec` sibling lead in the sense that mattered: what
those rows hold is not byte movement but per-push capacity checks and `Vec`
pointer reloads, `271,594` of the `985,172` being one line --
`RawVecInner::non_null` -- reloading the data pointer.

**`num/uint_macros.rs` at `446,352` is the naming artifact the round before this
one warned it would be.** Split by inlining parent and then by line: `110,605`
inside `decode_symbols` is `wrapping_add`, `wrapping_sub` and `wrapping_mul` at
one execution each per symbol -- the rANS state update, which upstream spells
the same way -- and `108,908` inside `main` is a single `checked_sub`. There is
no helper overhead here to remove; there is a loop body wearing a helper's file
name.

### The Mapping Loop That Derived A Corner It Was Already Holding

With the file view aimed at the decode's own groups rather than at the standard
library, the largest single concentration of bounds checks turned out not to be
in the connectivity decoder at all: `451,265` of `slice/index.rs` sat inside
`decode_attributes`, in the loop that builds the point-to-attribute-value map.

The loop walked faces, and from each face index and corner offset derived a
corner index -- `144,400` instructions of multiply-and-add, `2.67` a corner --
then asked three separately bounds-checked questions with it. But corner `c` of
the mesh **is** entry `c` of the corner table and entry `c` of the flattened
face list; the derivation was recovering an index the walk already had. Zipping
the two slices removes the arithmetic and lets the iterator carry the bound that
each of the three lookups was re-establishing. It also ends at the shorter of
the two, which is where the derived form stopped anyway -- a corner past the
table read as the invalid vertex and was skipped.

The stage goes `1,318,602 -> 921,508`. One decode at speed 5:

| payload | before | after | |
| --- | ---: | ---: | ---: |
| grid | `11,726,006` | `11,328,910` | `-3.4%` |
| ribbon | `17,762,200` | `17,334,128` | `-2.4%` |
| torus | `11,753,809` | `11,361,025` | `-3.3%` |
| fan | `11,346,788` | `10,977,148` | `-3.3%` |

This is the form the bounds-check nulls kept pointing at: not `get` in place of
test-then-index, which four rounds have now measured at nothing, but a walk
whose shape makes the question unnecessary.

### A Face's Degeneracy, Asked Once Instead Of Nine Times

`encode_geometry_data` was a `16.8M` blob where upstream names nine functions,
and the way in was the one the last handoff predicted: `#[inline(never)]` on
eleven helpers, for the profile run only. It costs `5.2%` in probe overhead and
splits the encoder cleanly. The ribbon at speed 5, against the same stages on
the C++ side:

| stage | Rust | C++ | |
| --- | ---: | ---: | ---: |
| `compute_opposite_corners` | `6,289,930` | `5,044,626` | `1.25x` |
| `break_non_manifold_edges` | `6,163,474` | `5,195,488` | `1.19x` |
| `compute_vertex_corners` | `4,650,685` | `3,055,125` | `1.52x` |
| `find_holes` | `3,930,658` | `2,179,402` | **`1.80x`** |
| `dfs_visit_from_corner_cpp` | `3,590,072` | (inside `EncodeConnectivity`) | |

`find_holes` was the outlier, and its cause was one question asked the wrong
number of times. `is_degenerated(face)` recovered the three vertices of a face
through `vertex`, `vertex_after` and `vertex_before` -- three bounds checks and
two in-face modulos to read three *consecutive* entries of one map -- and
`find_holes` asked it once per corner, three times per face, for an answer that
is a property of the face. The triple is a chunk, so one `get` answers it; the
walk groups by face, which keeps the corner visit order the traversal depends on
and asks once.

One encode at speed 5:

| payload | before | after | | C++ |
| --- | ---: | ---: | ---: | ---: |
| grid | `31,779,263` | `29,940,935` | `-5.8%` | `31,807,856` |
| ribbon | `46,431,431` | `44,524,718` | `-4.1%` | `43,987,191` |
| torus | `31,363,522` | `29,610,003` | `-5.6%` | `31,492,561` |

`find_holes` itself goes `3,930,658 -> 2,374,028`, which is `1.09x` of
upstream's from `1.80x`. Output sizes are unchanged and equal to the
reference's on all four payloads, which is the check that says two encoders were
given the same work.

### The Vertex Map's Reach, Without The Branch

`compute_opposite_corners` sizes its half-edge counters from how far the
corner-to-vertex map reaches, and took that maximum with a test that skipped the
invalid vertex. The test is what kept the fold scalar. The invalid vertex is
`u32::MAX`, so `wrapping_add(1)` sends it to zero -- which cannot win a maximum
unless every entry is invalid, and zero is the answer then as well. Same result,
one vectorized pass.

One encode at speed 5: grid `-394,287` (`-1.3%`), ribbon `-412,542` (`-0.9%`),
torus `-469,455` (`-1.6%`).

Where the encode stood at that point, one encode at speed 5, against the
same-platform `gcc -O3` build:

| payload | Rust | C++ | |
| --- | ---: | ---: | ---: |
| grid | `29,582,114` | `31,807,856` | `1.08x` ahead |
| ribbon | `44,169,588` | `43,987,191` | `1.00x` |
| torus | `29,148,690` | `31,492,561` | `1.08x` ahead |
| fan | `27,527,027` | `382,563,233` | `13.9x`, and meaningless |

The fan row is upstream's `O(valence^2)` corner table, restated on the encode
side and in instructions rather than microseconds. It says nothing about the
port. One more round moved all four again -- see below.

### The KD-Tree Encode, Counted For The First Time

Nothing benchmarked a KD-tree encode, so `pointcloud_drc` is the point-cloud
shape of `encode_drc`/`decode_drc` -- generated cloud, one operation, an
iteration count to subtract against -- on both sides, generator included. The
two agree on the output to the byte, `232,629` for the KD-tree path and `73,244`
for the sequential one on a `50,000`-point cloud, which is what says they were
given the same work.

What it found is **not** the six-copies-per-node pattern that gave `-23.4%` on
the KD-tree *decoder* and which this document has carried as the KD-tree
encoder's known shape ever since. Those rows cost under `2M` of `102M`. It is
`partition`, whose two-ended scan reached the axis through a whole point -- a
range slice, then an index into it -- and whose swap exchanged one component at
a time, re-proving both ends of the array on every one. The scan reads one
column, so it indexes the column; the swap exchanges two points, so it splits
once and swaps the two runs.

`101,615,894 -> 78,446,547`, **`-22.8%`**, output byte-identical -- which is the
check that counts here, because the permutation `partition` leaves is part of
the bitstream.

Where the point-cloud paths stand, `50,000` points, one operation:

| | Rust | C++ | |
| --- | ---: | ---: | ---: |
| KD-tree encode | `78,446,547` | `69,310,371` | `0.88x` |
| KD-tree decode | `41,243,515` | `43,113,031` | `1.05x` ahead |
| sequential encode | `48,403,831` | `53,141,840` | `1.10x` ahead |

The KD-tree encode is the one point-cloud path still behind, by `9.1M`, and
`slice/index.rs` on our side is `9.34M` against a reference that pays none. Two
attempts to shrink it further both regressed and are recorded below.

### Three Nulls From The Same Session

- **Hoisting a leaf node's per-axis bit widths out of its point loop:
  `+4,318,638` on the KD-tree encode (`+5.5%`).** A leaf holds at most two
  points, so precomputing three widths to use them at most six times costs more
  than the two lookups it replaces. The shape that wins on a long loop loses on
  a loop of two.
- **`zip` plus `mem::swap` in place of `swap_with_slice`: `+3,316,439`
  (`+4.2%`).** `swap_with_slice` on a run of three `u32` is already better than
  an element-at-a-time exchange the optimizer has to re-derive.
- **`filter().count()` in place of two indexed counting loops: `+23,793` to
  `+99,705` on the encode.** An iterator fold is not automatically the
  vectorized form; the maximum in the round above vectorized because removing
  the *branch* made it vectorizable, not because it became an iterator.

### The Corner Asked For Twice

With `find_holes` fixed and the counter sizing vectorized, the probe's remaining
ribbon stages read `break_non_manifold_edges` `1.19x`, `compute_vertex_corners`
`1.39x`, and `compute_opposite_corners` at `5,037,395` against `5,044,626` --
**parity, closed by the round above**. The first two are both dominated by
`corner_table.rs` and `slice/index.rs` with no `raw_vec`/`ptr::non_null` row
worth naming, which rules out the `Vec`-pointer-reload story that the decode's
growth rows tell and sends the search back to the source.

Four walks asked the table the same question twice in a row.

The non-manifold sweep computes `previous(current_c)` as `edge_corner`, and
then computes it *again* to key the sink slot. Nothing between the two
reassigns the corner and nothing writes the vertex map at all, so the second is
the first -- but LLVM does not fold it, because the `opposite_corners` stores on
the arm that leaves the loop sit in the way and it cannot prove they do not
alias. The three hole walks -- one in `find_holes` and two in `encode_hole` --
each test `opposite(corner)` against the sentinel and then ask for it again to
step onto it, which is a load and a bounds check per iteration of a loop whose
trip count is a vertex valence.

One encode at speed 5: grid `-442,310` (`-1.5%`), ribbon `-448,048` (`-1.0%`),
torus `-390,942` (`-1.3%`), fan `-370,749` (`-1.3%`).

**That closes the encode.** Against the same-platform `gcc -O3` build, one
encode at speed 5:

| payload | session start | now | | C++ | |
| --- | ---: | ---: | ---: | ---: | ---: |
| grid | `31,779,263` | `29,139,804` | `-8.3%` | `31,807,856` | **`1.09x`** ahead |
| ribbon | `46,431,431` | `43,721,540` | `-5.8%` | `43,987,191` | **`1.01x`** ahead |
| torus | `31,363,522` | `28,757,748` | `-8.3%` | `31,492,561` | **`1.10x`** ahead |
| fan | -- | `27,156,278` | | `382,563,233` | `14.1x`, meaningless |

The ribbon was the last payload behind on encode, and had been since the stage
split found it. It is not any more.

**And this is a general lesson about what the optimizer will and will not do
for you.** Three of this session's five landed rounds were the same shape --
a question asked more times than it has answers: a degeneracy per corner
instead of per face, an `opposite` to test and again to step, a `previous`
computed twice. None of them was folded by LLVM, and each was invisible in a
profile that stops at the function. They show up in a *per-line* reading of the
file, which is why `callgrind_by_line.py` is now committed beside the other
two.
### What The Clock Said About All Of It

Same platform, same protocol, base and head interleaved after a warm-up, so a
drift that hits one hits the other. `us` per operation, eleven rounds:

| | base min / median | head min / median | |
| --- | ---: | ---: | ---: |
| decode grid s5, `300` a run | `596` / `614` | `597` / `606` | `-1.3%` median |
| encode grid s5, `100` a run | `1322` / `1351` | `1237` / `1256` | **`-7.0%` median** |
| encode again, after the last round | `1328` / `1345` | `1231` / `1261` | **`-6.2%` median** |

**The encode's `-6.9%` in instructions was `-7.0%` in time, and `-8.3%` was
`-6.2%` on a noisier pair; the decode's `-3.4%` is not resolvable at all**,
with spreads of `2.8-3.2%` on the first encode pair, `4.6-5.0%` on the second,
and about `4%` on the decode pair. That is the sharpest evidence yet for what
the round before this one could only assert: the decode's independent work -- index
arithmetic, bounds checks -- issues in slots its dependent-load chain leaves
idle, so removing it moves the count and not the clock. The encode has no such
chain across its scans, and its instructions convert one for one.

**So the two halves need different metrics.** On the encode an instruction count
is a time estimate. On the decode it is an upper bound on what a change could be
worth, and a decode round that only moves off-chain work should not be quoted as
a speedup.

Through the pinned MSVC reference on Windows, `ITERS=120`, five rounds, System
allocator, above `1.00x` is the port ahead:

| payload | decode 0 | decode 5 | decode 8 | encode 0 | encode 5 | encode 8 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | `1.06x` | `1.24x` | `1.27x` | `1.67x` | `1.70x` | `1.70x` |
| ribbon | `1.05x` | `1.21x` | `1.29x` | `1.53x` | `1.52x` | `1.57x` |
| torus | `1.11x` | `1.10x` | `1.15x` | `1.61x` | `1.56x` | `1.58x` |
| fan | `1.08x` | `1.29x` | `1.31x` | `6.78x` | `17.29x` | `17.77x` |

Speed-0 decode cells carry `18-27%` spreads and are direction only; the fan
encode column is the reference's quadratic table, not the port, and is the one
row not re-taken after the last round. Encode spreads are `0.6-7.4%` and byte
counts match the reference in every cell.

### The Decode's Turn: Five Calls The Inliner Was Pricing Wrong

The reference is pinned on the machine that measures it this time: upstream
1.5.7 built from source beside the port, `gcc -O3 -DNDEBUG -g`, both drivers
built against it, both checked to decode to the same point and face counts
before a number was read. Ratios below are against that build; nothing here is
against the MSVC one, and the two are not interchangeable.

Where decode stood at the start, one decode of the seeded grid at speed 5:
`11,378,868` instructions against `9,850,737`, `1.15x`. At speed 0:
`26,126,917` against `21,024,211`, `1.24x`. On the clock the port was already
ahead everywhere -- `1.16-1.30x` at speeds 5 and 8 -- but speed 0 sat at
`1.03-1.05x` on grid, torus and fan, which is where a decode round should
start and where the counter agreed something was wrong.

**Four of the five rounds are the same finding: a small function the inliner
declined because of prose it would never execute.** Rust builds the message at
the call site -- `format!` is an argument struct and a formatting call, and
`"literal".to_string()` is an allocation and a copy -- so a function whose live
body is three stores is priced as though it were forty. `DracoError::new` has
been `#[cold] #[inline(never)]` for some time and that is not enough on its
own: what needs outlining is the *construction of the message*, one layer up.

- **The traversal observers** (`c2f1477`). Both attribute traversals record a
  visited vertex through a closure, and both were emitted as real calls: `17`
  instructions of prologue and epilogue per vertex on a closure taking six or
  seven arguments. One `#[cold] #[inline(never)]` helper for the test-log arm
  they share, and the prediction-degree one inlines. Speed 0 `-6.0` to
  `-8.3%`; speed 5 `-0.5%`.
- **The depth-first observer** (`6e95bff`) needed one thing more, because its
  two `Vec::push`es carry the reallocation path whether or not the capacity is
  there. `visited_vertices` gates the observer to one call per vertex and is
  the vertex count long, so both arrays are sized to it and written by index,
  with a `truncate` at the end for the walk that reaches fewer. Speed 5 `-1.8`
  to `-2.6%`, and speed 0 -- which runs the other traverser -- moved by `11`
  instructions, which is the control.
- **`mark_vert_not_hole`** (`8d78890`): a sentinel test, a bounds test and a
  store, called `8,836` times a decode and emitted as a call at `33`
  instructions each. Its `format!` sat two layers down, inside `vertex_index`.
  Speed 0 `-1.1` to `-1.4%`, speed 5 `-1.8%` on three payloads and `+3` on the
  ribbon, which never reaches the call: a boundary ribbon leaves every vertex a
  hole vertex, and a call-count profile of that payload lists no callee at all
  above fifty calls.
- **The active-corner stack's three accessors** (`f49a852`), each a `last`/`pop`
  behind an `ok_or_else` with its own `format!`. One shared cold constructor.
  All eight cells negative, `-0.24` to `-0.50%`.

The fifth round is the constrained multi-parallelogram predictor (`e8e5da8`),
which is `40%` of a speed-0 decode -- `9,524,649` against the reference's
`7,755,480` -- and where the excess was the shape of its questions:

- **Six data-dependent branches asking one question.** Are all three
  neighbours of the opposite corner decoded, and decoded before this entry:
  three tests against `-1` and three against `data_id`. `-1` is the only value
  the map holds for "not decoded", and read as a `u32` it is past every data
  id, so `x >= 0 && x < data_id` is exactly `(x as u32) < data_id as u32` and
  the largest of the three answers for all three. Two maxima and a comparison,
  all `cmov`, where six branches on decoded data had no pattern to learn. The
  reading needs `data_id` to fit in a `u32`, which is now checked once above
  the loop.
- Three ids the qualifying pass proved non-negative and the prediction pass
  re-tested: held as `u32` now, so the test is gone by typing.
- Three range tests where the widest offset decides: one `max`.
- The crease-edge context is the parallelogram count, fixed for an entry, so
  the flag row and the position in it are read once rather than re-indexed per
  parallelogram.
- Two fills that a copy immediately overwrote, replaced by `copy_from_slice`.

Speed 0 `-4.1` to `-6.0%`; speed 5 unchanged, which is the control -- that
predictor is speed 0's, and speed 5 runs the plain parallelogram.

A sixth round came out of the same predictor and out of the instrument the
first four came from. **A call-count profile of a speed-0 decode listed
`__memset_avx2_unaligned_erms` at `9,213` calls, one per decoded entry, twelve
bytes each** -- the accumulator being zeroed before the parallelogram terms
were summed into it. LLVM recognises a zero-fill over a runtime-length `Copy`
slice and calls out to `memset` whether it is written as `fill`, as an indexed
loop or as `iter_mut`; rewriting it three ways changes nothing. So the zeroing
stops existing: a sum of wrapping adds does not care what it started at, and
the first parallelogram actually used sets the accumulator instead. Speed 0
`-1.1` to `-1.7%` (`9e2745b`), speed 5 the control again and unchanged.

**A call count is a cheap instrument and this document had not been reading
it.** Four of these six rounds are calls that should not have been calls, and
three of the four were found by listing callees by count rather than by cost --
a row of `9,213` twelve-byte `memset`s is invisible in an instruction total
(`276K` of `22M`) and obvious the moment the calls are counted.

**Where the five rounds land.** One decode, callgrind, against the
same-platform `gcc -O3` build:

| payload | speed 0 start | now | | speed 5 start | now | |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| grid | `26,126,917` | `22,330,860` | `-14.5%` | `11,378,868` | `10,856,829` | `-4.6%` |
| ribbon | `28,292,777` | `24,255,311` | `-14.3%` | `17,394,656` | `16,772,010` | `-3.6%` |
| torus | `26,290,727` | `22,539,706` | `-14.3%` | `11,411,610` | `10,898,768` | `-4.5%` |
| fan | `23,657,640` | `19,906,668` | `-15.9%` | `11,022,277` | `10,534,991` | `-4.4%` |

The grid's instruction ratio goes `1.24x -> 1.06x` at speed 0 and
`1.15x -> 1.10x` at speed 5 -- and the speed-5 figure still carries the
`memset`/`memcpy` unit: `740K` of our `10.86M` are libc fill and copy rows
counted per byte, against the reference's `286K`, so the ratio of *work* is
nearer `1.06x` there too.

**And this time the counted win converts, which is the round's other finding.**
Base and head interleaved, four rounds of `150` decodes each, minima:

| payload | speed 0 counted | clocked | speed 5 counted | clocked |
| --- | ---: | ---: | ---: | ---: |
| grid | `-14.5%` | `-11.5%` | `-4.6%` | `-3.6%` |
| ribbon | `-14.3%` | `-11.7%` | `-3.6%` | `-2.0%` |
| torus | `-14.3%` | `-11.0%` | `-4.5%` | `-3.0%` |
| fan | `-15.9%` | `-12.6%` | `-4.4%` | `-3.2%` |

All eight cells negative, and every per-round difference behind them. **That does not overturn the standing lesson that a decode's
instruction count is an upper bound on time -- it says which instructions.**
What came off here is call prologue and epilogue: argument marshalling, stack
traffic, a return through memory. That is on the critical path in a way a
predicted bounds check off the dependent-load chain is not, and the two convert
at completely different rates. A decode round that removes calls can be quoted
as a speedup; one that removes index arithmetic still cannot.

Against the same reference on the clock, minima of three runs of `150`
decodes, above `1.00x` is the port ahead:

| payload | speed 0 | speed 5 | speed 8 |
| --- | ---: | ---: | ---: |
| grid | `1.15x` | `1.24x` | `1.27x` |
| ribbon | `1.34x` | `1.37x` | `1.33x` |
| torus | `1.19x` | `1.15x` | `1.19x` |
| fan | `1.23x` | `1.30x` | `1.32x` |

Every cell is ahead, and the speed-0 column -- `1.03-1.05x` on three of four
payloads when the session started -- is the one that moved. The reference
column is the control across the session and held: grid s0 `2,514 -> 2,522` us,
grid s5 `1,497 -> 1,449`.

Decoded output was checked byte-for-byte after every round, not just
`cargo test`: `examples/dump_decoded.rs` writes every face and every attribute
value in decode order, and each round's twelve seeded payloads and 33
`testdata` `.drc` files were `cmp`-ed against the same dump from its parent
commit.

#### Two nulls and a retraction from the same session

- **Pre-sizing the prediction-degree traverser's output arrays** the way the
  depth-first one was pre-sized: `+79,949` on the grid, `+134,255` on the
  torus, `+121,878` on the fan, `-72,560` on the ribbon. The grid figure is
  `9,216` vertices times the eight bytes of the two arrays -- exactly the fill.
  That observer already inlines after the cold-arm round, so there was no
  inlining to buy and only the fill to pay. **A `push` into capacity that is
  already there costs about what the indexed write replacing it costs; what is
  worth removing is an inlining barrier, not the bookkeeping.**
- **Filling the corner table once instead of per face**, the standing lead
  against upstream's `CornerTable::Reset`, is on branch
  `reject/corner-table-prefill` with its measurements. It does what it was
  designed to do -- `reconstruct_mesh` goes `3,282,659 -> 2,840,727`, the
  per-face capacity tests and `Vec` bookkeeping gone -- and the whole-decode
  count does not move, because `memset` goes up by `433,226`, which is `18,050`
  faces times the `24` bytes of the two tables to the byte. Callgrind counts a
  `rep stosb` once per byte; in time that fill is about `13.5K` cycles against
  a decode of some three million, so the work genuinely came off. The clock
  cannot see it either: five of eight rounds negative at speed 5 with the
  base-to-base floor moving as much. A real reduction in work, no measurable
  benefit, and it buys a window in which `num_corners()` reports the filled
  bound rather than the faces built -- an argument that has to be made
  carefully, on the malformed-input path. Not worth it for nothing.
- **Retracted: "our decode mispredicts branches `1.89x` as often as the
  reference".** It does not. That ratio came from a plain release build of the
  port against the reference's `-g` build; taken on two builds carrying debug
  info it is `18,617` against `19,539`, `0.95x`, and the port is ahead.
  **Callgrind's branch predictor is indexed by branch address, so `Bcm` is
  layout-sensitive in a way `Ir` is not** -- two builds of identical source
  read `36,876` and `18,617` on the same input. Compare `Bcm` only between
  builds made the same way, and prefer `Ir`, which does not move.

On the same matched pair the counters that do compare are, per decode of the
grid at speed 5 and before the last two rounds: instructions `1.13x`, data
reads `1.35x`, data writes `1.22x`, D1 read misses `1.36x`, last-level misses
`1.05x`. A third of all our data reads are `raw_vec`, `vec` and `slice/index`
-- `Vec` header reloads and the length loads bounds checks make -- against a
reference whose `IndexTypeVector` does the same thing through
`stl_vector.h`. That is the shape of what is left.

### One Tex-Coord Predictor, And An Exact Wrap Reconstruction -- Both Flat

The portable tex-coord prediction existed twice -- the decoder's body and the
encoder's -- and the copies had drifted: the encoder wrapped where the decoder
refused, and an input whose scaled arithmetic leaves `i64` produced a stream
nothing could read. The prediction is one body of code now
(`MeshPredictionSchemeTexCoordsPortablePredictor`, run by both schemes with an
`is_encoder` flag), its discipline is upstream's -- refuse at the three guards,
wrap past them -- and the reproducer moved back from `fuzz/known_failures/`
into the seed corpus.

Unifying the predictor alone did not close the reproducer. Instrumenting both
sides showed their predictions agreeing entry by entry; the divergence was one
step below, in the wrap transform's reconstruction: `prediction + correction`
overflows `int32` (2,181,578,240 on the reproducer), the `uint32` add C++ uses
wraps the same way, and the transform's single wrap step cannot reach a value
that left the type. C++ 1.5.7 aliases identically there -- upstream cannot
round-trip this mesh through itself either. The decoder now takes the sum in
`i64` when the `int32` add would overflow (`checked_add` with an `i64`
fallback), which is provably exact: the correction was wrapped to half a span,
so the exact sum sits at most half a span outside the range and the single
wrap lands on the original. Recorded in COMPATIBILITY.md as a divergence from
C++ on exactly those inputs.

Measured flat, both directions, paired `ABBA` over `24` rounds of `2` s
against the previous commit, four binaries (two layout-perturbed builds per
condition), System allocator:

- decode, Bunny speed-1 payload: median `+0.064%`, signs `12`/`24`. The
  `checked_add` sits on the wrap transform's hot path -- every wrap-predicted
  component of every decode takes it -- and costs nothing measurable; the
  per-round differences reach `+-8%` on this noisy session, with both signs
  throughout.
- encode, Bunny speed-1: median `+0.39%` in the previous tree's favor, signs
  `13`/`24` -- samples of zero.

Encoded bytes are byte-identical to the previous commit at both benchmark
speeds, and the corpus replay (`-O -a`) runs in CI, where the reproducer is
now a seed that holds the fix down instead of ending the campaign.

### One Owner For The Parents, And Their Copies -- Encode Flat

The portable-parent invariant had its decode side structural and its encoder
side still spread: "is this a parent" was re-derived inline at three sites
from the attribute type plus the speed/scheme check, the copies lived in two
stores at once (`MeshEncoder::portable_attributes` searched by id, and a
second `Vec<Option<PointAttribute>>` local to the non-group encode loop,
pushed in the same iteration and provably identical data -- it had no reader
at all), and `get_portable_attribute` answered a missing registration with
the raw attribute, reading as success what upstream answers from a mark.

One owner now holds both facts: `ParentAttributes`, whose `register` takes
the copy as an argument and whose membership *is* the mark, so a parent
without a registered copy is unrepresentable at the type's API rather than
asserted afterwards. `is_prediction_parent` is the single derivation; the
non-group store is deleted; `get_portable_attribute` answers registered
copies only, and upstream's
`portable_attribute_ != nullptr ? portable : attribute()` ternary now sits
explicitly in the binding helper that needs both halves instead of folded
into the lookup. In the group path, a parent's copy is registered on the
owner where later groups' predictors reach it, and a non-parent's own-encode
copy stays in the group-local collection it always effectively lived in.

Encoded bytes did not move: byte-identical to the previous commit on the
Bunny at speeds 1 and 5. Encode measured flat. Speed 1 -- the cell where
parent registration and binding actually run -- paired `ABBA`, `24` rounds:
median `+0.19%`, signs `11`/`24`, samples of zero. Speed 5, where no parent
scheme runs and the changed code strictly removes the upsert loop, first
read `+0.9%` with non-overlapping build clusters across `4` layout-perturbed
builds per side -- and did not survive a re-sweep: the same binaries, with
one previous-tree build perturbed by swapping two function definitions,
interleaved (previous `14,186`/`14,148` us against head `14,164`/`14,158`),
the gap reversed sign between sweeps, and the absolute level drifted `+2.5%`
underneath both. Machine, not code.

### The Encoder Binds By Version Too -- And Still Flat

The structural parent binding started on the decode side only, and the decode
side was not even reading the version it bound by: the mesh path hands
attributes to their decoders through a `PointCloudDecoder` it constructs on
the spot, so `bitstream_version` read `0` for `48` of `54` bindings over
`decode_all_testdata` and every fallback took the pre-2.0 branch. That is
fixed (`set_bitstream_version` from the mesh path; the version fields
ungated, which also repairs `--no-default-features --features decoder`), and
with the real version in place the encoder-side disagreement became visible
and got the same treatment: the encoder now binds by the rule the decoder
runs -- the registered portable copy when the position has one it may read,
the attribute itself only below 2.0 when it does not, and at 2.0+ nothing at
all, failing where upstream's decoder fails. The scheme no longer decides
what its parent is: the deprecated tex-coord predictor reads real positions,
but from 2.0 there are no real positions on offer to anyone, and
`downgrade_without_position_parent` now asks the version instead of the
method.

Decode cost, again by construction: the plumbing is a version read once per
decode, and the binding decisions it changes happen once per binding. Four
decode-benchmark binaries (two layout-perturbed builds per condition) against the
previous commit, `30` interleaved rounds of `2` s on the Bunny speed-1
payload (geometric-normal predictor on the hot path): medians lean `+0.7` to
`+0.8%` toward the previous tree -- and the speed-5 control payload, whose
decode path the change does not touch, leans `+0.6` to `+0.8%` the same way.
Paired `ABBA` reruns agree: subject `+0.58%` median with signs `17`/`24`,
control `+0.72%` with signs `16`/`24` -- the same lean, same magnitude, both
directions, which is the machine and not the code. Flat. The encoded streams
are byte-identical to the previous commit at both speeds, so the encoder's
output on automatic selection did not move either.

### The Portable Parent, Made Structural -- And Measured Flat

The portable-attribute invariant -- a prediction scheme reads its parent only
through the portable `int32` copy, never the source attribute -- was honoured
by convention and had broken twice from the outside (a `uint32` position read
unsigned, a float position reaching the geometric-normal predictor at its own
type). The fix landed as structure: a `PredictionParent` view in
`portable_attribute.rs` that a predictor holds instead of a `&PointAttribute`.
It exposes no buffer and no data type, only the point-to-entry lookup and the
one canonical widening read; the two per-predictor copies of
`read_component_as_i64` (which disagreed on floats, `uint64` and NaN) and the
deprecated scheme's `read_component_as_f32` all collapsed into it. The
`portable` constructor validates the declared type against the set the
portable pass writes and refuses a float or 64-bit attribute outright, which
is the binding C++ makes and the one both bugs travelled through; `legacy` is
the pre-2.0 contract, version-gated at the decoder's three binding sites. The
encoder's selection downgrades to `Difference` when the position has no
portable parent a scheme may read (the form upstream's outright refusal takes
here), and the non-group encode path now registers the parent's portable copy
it previously fell back around.

Decode cost, by construction: the parent binding is a view and happens once
per decode; the hot read is the same byte read and widen as the functions it
replaces, through a struct with no discriminant. No new allocation. Measured
that way and it held:

- Four decode-benchmark binaries -- two builds per condition, perturbed inside
  `sequential_integer_attribute_decoder.rs` so their layout differs -- on a
  Bunny payload encoded at speed 1 (the geometric-normal predictor on the hot
  path), interleaved `30` rounds of `2` s, System allocator.
  Parent medians `10,970.8` / `10,993.3` us/decode; this tree `10,886.4` /
  `10,931.6` -- `-0.5` to `-0.7%` in the medians. But the control payload
  (speed 5, no parent-reading scheme anywhere) leaned the same way
  (`-0.4` to `-0.9%`), so the lean is the machine, not the code.
- A paired `ABBA` rerun (order alternating per round, `24` rounds) on the
  speed-1 payload: median paired difference `-0.086%`, signs `14`/`24` --
  samples of zero. Per-round differences reach `+-4%`; the build-to-build
  floor is `0.8-1.1%`. Nothing above that floor is claimable, and the two
  independent sweeps do not agree on a sign beyond the control's own lean.
- The encoded streams are byte-identical between parent and this tree at
  both speeds (`67,352` bytes at speed 1, `100,588` at speed 5), so the
  decode payload -- and the encoder's output on a real asset -- did not move
  either.

Recorded as flat. The structural claim rests on the type system, not on a
speed number.

### The Small-Mesh Encode Cost, Reproduced Against Its Own Hypothesis

`actionable_status.yaml` carried `encode-setup-cost-on-small-meshes`: the 2.0
series was `1-11%` faster encoding an 18k-face mesh and `3-13%` slower over the
real corpus, whose meshes are mostly under `170` faces, and it named the
memoisation commits -- the entropy memo, the geometric-normal position memos --
as the shape that inverts when the element count is small. Its own next step
was to measure those allocations rather than infer them from two profiles. Both
halves of that reading are now measured, and both are wrong: the effect is
real but an order of magnitude smaller and confined to one payload, and the
memos are not what causes it.

**Three revisions, one harness.** `7a277ff` (before the series), `f18f3e1`
(after it) and `4353e7a` (today), each built from a detached worktree with
HEAD's `[profile.release]` copied in -- **neither older revision sets one**, and
`codegen-units = 1` plus fat LTO are worth `3-7%` of an encode by themselves,
which is larger than the effect being read and would have been charged to the
code. `encode_loop` and `counting.rs` are copied from this tree into all three,
so the harness is the same source as well. Seven rounds, the three sides
alternating within each round, one core, high priority, `us/encode` over
`150-20,000` iterations by payload. The `cpp` row is the same C++ library
linked into all three binaries: the control.

| payload | faces | speed | `7a277ff` | `f18f3e1` | today | series | signs | today |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| annulus | 8 | 1 | `5.9` | `5.9` | `4.8` | `1.036x` | `5/7` | `0.842x` |
| annulus | 8 | 5 | `5.8` | `6.0` | `4.9` | **`1.036x`** | **`7/7`** | `0.852x` |
| annulus | 8 | 9 | `7.0` | `7.1` | `6.3` | `1.014x` | `5/7` | `0.900x` |
| cube_att | 12 | 1 | `11.3` | `11.0` | `10.0` | `0.983x` | `0/7` | `0.882x` |
| cube_att | 12 | 5 | `10.2` | `10.1` | `9.5` | `1.010x` | `4/7` | `0.930x` |
| cube_att | 12 | 9 | `8.9` | `8.7` | `6.9` | `0.989x` | `2/7` | `0.782x` |
| test_nm | 170 | 1 | `96.0` | `83.0` | `71.5` | `0.855x` | `0/7` | `0.742x` |
| test_nm | 170 | 5 | `48.8` | `48.8` | `39.4` | `1.000x` | `3/7` | `0.817x` |
| test_nm | 170 | 9 | `48.5` | `48.1` | `41.1` | `0.994x` | `1/7` | `0.855x` |
| sphere | 224 | 1 | `117.6` | `98.8` | `88.6` | `0.855x` | `0/7` | `0.752x` |
| sphere | 224 | 5 | `58.6` | `57.9` | `47.9` | `0.993x` | `1/7` | `0.837x` |
| sphere | 224 | 9 | `51.8` | `51.4` | `41.6` | `1.000x` | `3/7` | `0.829x` |
| test_grid | 19,602 | 1 | `6,637` | `5,753` | `4,850` | `0.860x` | `0/7` | `0.724x` |
| test_grid | 19,602 | 5 | `2,573` | `2,490` | `1,829` | `0.960x` | `1/7` | `0.710x` |
| test_grid | 19,602 | 9 | `2,462` | `2,272` | `1,721` | `0.942x` | `0/7` | `0.683x` |
| *control, C++* | 8 | 5 | `19.0` | `19.0` | `19.0` | `1.000x` | `0/7` | `1.000x` |

`series` is `f18f3e1`/`7a277ff` and `today` is `4353e7a`/`7a277ff`, both as the
median of the seven per-round ratios; `signs` counts the rounds in which the
series read slower. The control moved by nothing in either direction and its
signs are `0/7` and `2/7`, so the machine contributed nothing to any row.

**One cell resolves, and it is not the one the item described.** The 8-face
mesh at speed 5 is `3.6%` slower after the series in all seven rounds, spread
`[1.017..1.071]`. Its speed-1 and speed-9 neighbours lean the same way at
`5/7` signs and do not resolve. Every payload from `12` faces up is inside its
own spread with scattered signs, and at speed 1 the series is a `14-15%` win
from `170` faces upward. So the corpus figure of "`3%` to `13%` slower across
speeds `1` to `9`" does not reproduce as a property of small meshes: what
reproduces is `3.6%` at eight faces at one speed, and it is gone by twelve.

**The allocation counts refute the mechanism outright, with no noise in them.**
Per encode, counted by the harness's global allocator:

| payload | faces | speed | `7a277ff` | `f18f3e1` | today |
| --- | ---: | ---: | ---: | ---: | ---: |
| annulus | 8 | 5 | `96` | `96` | `85` |
| cube_att | 12 | 5 | `154` | `154` | `152` |
| test_nm | 170 | 5 | `158` | `158` | `123` |
| test_grid | 19,602 | 5 | `150` | `150` | `86` |
| test_grid | 19,602 | 1 | `10,309` | `10,323` | `263` |

The series changed the count by **zero** on every speed-5 cell, small meshes
included, and by `+2` to `+14` only at speed 1, which is the speed where it
wins by `14%`. A memo whose setup is the cost has to allocate the memo; these
do not, because the entropy cache grows lazily from empty and the
geometric-normal caches need a normal attribute, which the 8-face payload does
not have. Whatever the `3.6%` is, it is per-call *work* -- the memo lookups'
own comparisons on an input too small to amortise them, which is the same
mechanism `e568bb6` recorded when capping the entropy memo cost `1.2%` -- and
it is not setup that a face-count gate could skip.

**None of it stands today.** Today's revision is faster than the pre-series one
on every payload and every speed measured, `0/7` signs throughout: `0.85x` on
the eight-face mesh that the series had slowed, `0.68-0.72x` on the 18k one.
The rounds after `f18f3e1` -- the release profile among them -- more than repaid
the small-mesh cost, and `test_grid` at speed 1 shows where the allocation work
went: `10,309` allocations per encode down to `263`.

**What is left is a floor, not a regression.** An eight-face encode costs `4.9`
us today, of which the marginal cost of its faces is `0.75` us at the `0.093`
us/face `test_grid` pays -- so roughly `85%` of a tiny encode is per-call cost.
The `84` allocations behind it do not scale: the same count answers for eight
faces and for `19,602`.

### The Per-Call Floor, Named In Full -- And Reuse Buys None Of It

`SAMPLE_ALLOC_LIMIT` (new, beside `SAMPLE_ALLOC_MIN`/`MAX`) lifts the
`64`-backtrace budget, so a bounded per-call count can be read in full rather
than sampled. All `84` allocations of one 8-face position-only encode at speed
`5`, grouped by the frame that made them:

| n | site |
| ---: | --- |
| `14` | `encode_edgebreaker_attributes_split` |
| `8` | `MeshEdgebreakerEncoder::encode_connectivity` |
| `7` | `generate_attribute_traversal` |
| `7` | `SequentialIntegerAttributeEncoder::encode_values` |
| `6` | `EncoderOptions::clone` <- `MeshEncoder::encode` |
| `8` | `symbol_encoding` and the rANS encoder below it |
| `13` | `CornerTable::init` and its two sweeps |
| `4` | `MeshEdgebreakerEncoder::new` |
| `3` | the harness's own `Mesh::clone`, outside the timed region |
| `14` | header, buffer, holes, split events, quantization parameters |

`22,030` bytes in total, `16,384` of them one allocation: the raw scheme's
frequency table in `encode_symbols`, sized by the largest *symbol value* rather
than by the `24` symbols an 8-face mesh has -- the same shape
`MAX_DENSE_SYMBOL` bounds in `shannon_entropy.rs`, and upstream's own design.

**There is no dominant block.** The largest is `14` of `84`, and the size
histogram is a long tail of `8`, `16` and `32`-byte allocations -- a `Vec` per
attribute, per component, per traversal -- rather than one buffer worth
naming. `EncoderOptions::clone` is the only entry that is pure bookkeeping: it
copies two `HashMap`s of `String` keys that are string literals at every call
site in this tree, and it is `7%` of the count, worth about `0.24` us on the
8-face encode and `0.01%` on any real payload. That is below what a clock can
resolve on anything but the tiny mesh, so it stands as a counted change if it
is ever made, not a timed one.

### The Options Clone, Made -- As A Counted Change

Made, and counted rather than timed, as the paragraph above said it would be.
`EncoderOptions` now keeps its two maps behind an `Arc`; the clone at the top
of `MeshEncoder::encode` and `PointCloudEncoder::encode` is a reference count,
and a setter on a shared bag copies the maps once for itself (`Arc::make_mut`)
rather than every encode paying for a copy nobody writes to. Same harness,
`ALLOC=1`, one round, speed `5`:

| payload | faces | before | after | bytes |
| --- | ---: | ---: | ---: | ---: |
| annulus | 8 | `84` | `79` | `111`, unchanged |
| cube_att | 12 | `147` | `144` | `91`, unchanged |

The bag the harness builds has two global keys and one or two attribute
entries, so the five and three are the map tables and the `String` keys the
deep clone used to copy. The floor is now `79` on the eight-face mesh, and the
table above it names every one of them: no block larger than `14`, nothing
that is bookkeeping rather than an encode's own state. The status item that
asked for this is closed on that reading, not on a clock.

### The Reuse Two Items Proposed, Which Was A Correctness Bug

Both status items put their win at the API: an "additive reuse entry point" so
a caller decoding or encoding many files does not pay the setup each time. The
API already allows it -- `MeshEncoder::encode` takes `&mut self` and
`MeshDecoder::decode` takes `&mut Mesh` -- so `REUSE_ENCODER=1` and
`REUSE_DECODE=1` (both new, an env switch read outside the timed loop, so both
arms are the same binary) measure it directly.

**Encode: nothing, deterministically.** `reset_derived_state` `clear`s a few
`Vec`s and sets the corner table, the edgebreaker encoder and the attribute
traversal to `None`, which drops everything that costs anything. A reused
encoder saves `2-3` allocations of `85`, and seven interleaved rounds put every
payload inside its own spread (`1.008x` to `1.061x`, signs `1/7` to `3/7`).

**Decode: the first reading was `0.72x` on the 18k mesh, and it was an
artefact.** Before believing it, the reuse was pinned by a test -- and the test
failed. `decode` never cleared the mesh it was given, and every stage below it
appends: a position/normal/texcoord stream decoded twice into one mesh came out
with six attributes, twenty times with sixty, the first of each set stale. The
point and face counts stayed right the whole way, which is why no existing test
saw it, and why the benchmark did not either: the "reused" arm was never
freeing the previous decode, and *that* is what made it look faster.

The fix is `Mesh::clear`/`PointCloud::clear` and a clear on entry to both
public `decode`s. Re-measured against it, seven rounds, same protocol:

| payload | faces | fresh | reused | reuse/fresh | signs |
| --- | ---: | ---: | ---: | ---: | ---: |
| annulus | 8 | `2.2` us | `2.1` us | `0.952x` | `6/7` |
| cube_att | 12 | `6.2` us | `6.1` us | `0.983x` | `6/7` |
| test_nm | 170 | `16.1` us | `16.0` us | `0.958x` | `4/7` |
| sphere | 224 | `18.8` us | `17.8` us | `0.960x` | `5/7` |
| cube_subd | 3,072 | `104.8` us | `90.6` us | `0.914x` | `7/7` |
| test_grid | 19,602 | `773.2` us | `784.0` us | `1.021x` | `2/6` |
| mix-large | round robin | `238.9` us | `231.1` us | `0.975x` | `6/7` |
| mix-small | round robin | `11.4` us | `11.3` us | `0.983x` | `4/7` |

`mix-large` and `mix-small` decode four differently-sized streams round-robin,
which is the caller both items describe -- one payload repeated hands the
reused mesh buffers already exactly the right size, and that is the best case
rather than the case. The `0.72x` is gone. What is left is one cell at
`0.914x` with `7/7` signs and nothing resolvable anywhere else, including on
the largest payload and on both mixes.

Deterministically, reuse now saves `2-3` allocations and the faces `Vec`:
`0.22` MB of `1.57` on `test_grid`, `0.07` of `0.50` on the mix. `clear` keeps
the face list's capacity and the attribute list's spine but drops each
attribute's `DataBuffer` with it, so the values -- which are the bytes -- are
re-allocated either way.

So the entry point neither item asked the price of would not have paid, and
what the exercise produced instead is the correctness fix. Retaining the
attribute buffers across decodes is the version that could still pay, and it is
a different change: the decoder would have to reuse an existing
`PointAttribute` whose layout matches, which risks leaving a previous decode's
values behind wherever the new one does not overwrite -- the same class of bug
as the one just fixed, with no count to catch it.

### The Attribute Storage, Kept -- And It Pays

The item's one remaining shape, built and clocked. `PointCloud::clear` now
takes each dropped attribute's value bytes and explicit map, empties them, and
keeps them; `add_attribute` hands one pair to the next attribute that arrives
with no storage of its own -- which is every attribute a decode creates, since
they are `init_deferred` and sized by whichever stage writes their values. A
`release_spare_storage` frees the pool for the caller who does not want a
cleared mesh to hold its largest decode's memory.

**The staleness risk the item priced is absent by construction, not by
testing.** The storage arrives with length zero and only capacity, and every
path that grows a `DataBuffer` -- `resize`, `try_resize`, `update` -- zero-fills
what it grows into, so a reused attribute reads exactly what a fresh one
reads. The test that pins reuse across differing streams
(`a_reused_decoder_and_mesh_decode_what_fresh_ones_do`) passes unchanged, and
`point_cloud.rs` pins the handover itself: storage kept, handed over empty,
zeros and invalid indices where nothing was written.

**Counted first.** `decode_loop` grew a third arm: `DROP_SPARE=1` alongside
`REUSE_DECODE=1` clears the mesh and releases the pool *before* each decode,
which is exactly the `clear` of the previous round. (The first cut released
*after* each decode and measured nothing -- by then the pool is already empty,
because the decode's own `clear` had filled it and its attributes had drained
it. A switch that does not change the count is not a switch.) Allocations and
MB per decode at speed 5, 40 iterations, deterministic:

| payload | faces | fresh | reuse, released | reuse, kept |
| --- | ---: | ---: | ---: | ---: |
| annulus | 8 | `42` / `0.02` | `41` / `0.02` | `38` / `0.02` |
| cube_subd | 3,072 | `43` / `0.26` | `42` / `0.22` | `39` / `0.20` |
| test_grid | 19,602 | `45` / `1.57` | `44` / `1.36` | `41` / `1.21` |
| mix-small | round robin | `75` / `0.06` | `73` / `0.06` | `68` / `0.05` |
| mix-large | round robin | `60` / `0.50` | `58` / `0.44` | `55` / `0.40` |

`mix-small` is annulus, cube_att, test_nm, sphere; `mix-large` is test_nm,
sphere, cube_subd, test_grid -- both round-robin, the composition recorded
here because the previous round did not. The pool saves the values and the
map: on `test_grid` `120,000` bytes of positions and `10,000` map entries,
`0.15` MB of the `1.36`. What is left at `1.21` MB is the decoder's own --
corner table, portable attribute, traversal -- and no mesh-side retention
reaches it.

**Then clocked, because the arithmetic said it could resolve.** Three small
allocations against a `1.9` us decode is several percent, not the `0.01%` the
encode-side item was. One binary, three arms per payload rotated within each
round, one core, high priority, seven rounds, `us/decode` printed to three
places; the table is the median of per-round ratios with the signs beside it:

| payload | faces | released | kept | kept/released | spread | signs | kept/fresh | signs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| annulus | 8 | `1.932` | `1.840` | **`0.955x`** | `[0.950..0.975]` | **`7/7`** | `0.947x` | `7/7` |
| cube_att | 12 | `5.731` | `5.518` | **`0.961x`** | `[0.954..0.979]` | **`7/7`** | `0.943x` | `7/7` |
| test_nm | 170 | `14.98` | `14.71` | `0.987x` | `[0.930..1.111]` | `5/7` | `0.987x` | `5/7` |
| sphere | 224 | `16.61` | `16.61` | `0.991x` | `[0.981..1.071]` | `5/7` | `0.953x` | `6/7` |
| cube_subd | 3,072 | `79.9` | `78.9` | `0.990x` | `[0.950..1.015]` | `4/7` | `0.930x` | `7/7` |
| test_grid | 19,602 | `784.1` | `727.9` | **`0.953x`** | `[0.909..0.965]` | **`7/7`** | `0.954x` | `5/7` |
| mix-small | round robin | `9.999` | `9.835` | **`0.979x`** | `[0.911..0.995]` | **`7/7`** | `0.935x` | `7/7` |
| mix-large | round robin | `204.5` | `196.8` | `0.975x` | `[0.952..1.027]` | `5/7` | `0.952x` | `6/7` |

Four cells resolve at `7/7` -- the two tiniest meshes, the largest, and the
small mix -- and all eight medians lean the same way with nothing in the
matrix leaning back, which is the pattern that means direction rather than
drift. The 18k-face cell is the one the arithmetic did not predict: `0.15` MB
is not a malloc's worth of `770` us, and what the clock is seeing there is the
page-level cost of a `120` KB block cycling through the heap -- decommit on
free, faults on first touch -- which the kept block never pays. The
mid-sized meshes sit inside their spread, as three allocations against `15-80`
us should.

So the item that opened at "`21-28%`", was refuted to a bug, then re-measured
to nothing, closes on `4-5%` for the callers it named: the small-mesh one and
the reuse one. The retention is the cost -- a cleared mesh keeps its largest
decode's storage -- and `release_spare_storage` is the way out of it.

### A Refresh, No Change Since The Attribute-Storage Round

No optimization work in this round -- a re-run of `model_matrix` at
`0667cfe1` (the attribute-storage-retention commit above) to check the Named
Models table still describes the current binary, since the standing figures
had drifted across several intervening rounds without being re-measured
against real models. Same command, same three payloads, speed 4, 10-bit
positions, pristine 1.5.7, one thread, nine rounds of twenty, run twice for a
same-session repeat:

| model | run 1 enc x | run 2 enc x | run 1 dec x | run 2 dec x |
| --- | ---: | ---: | ---: | ---: |
| bunny | `1.63x` | `1.61x` | `1.39x` | `1.38x` |
| lamp | `1.44x` | `1.45x` | `1.31x` | `1.32x` |
| car | `1.72x` | `1.72x` | `1.73x` | `1.75x` |

All three payloads wrote byte-identical output on both sides in both runs.
Against the table this document already carried, every ratio moved by
`0.03x` or less -- inside the run-to-run spread the earlier round itself
reported, not a regression. The full figures are folded into the Named
Models table above rather than kept separately, per this document's own
practice of quoting absolutes from one run rather than carrying them between
snapshots.

### KTX2: Constant Tables, Built Per Decode

2026-09-24, `draco-texture`, Windows, against the vendored reference in
`tools/basis-cpp-oracle` (revision `9bebe16`, built by its own `build.rs`).

Found through the fuzzer rather than a profile. `ktx2_transcode` ran at 12
executions a second on CI where its own comment recorded fifty, and at 2.8 ms a
file without instrumentation. Three converters built lookup tables that depend
on nothing but constants, and each decode built them again:

| converter | per-decode work | used by |
| --- | ---: | --- |
| `Bc1Converter` | ~1.3 million candidates | ETC1S to BC1, and to BC3's colour half |
| `AstcConverter` | ~600,000 candidates | ETC1S to ASTC |
| `Bc7Converter` | ~12.6 million candidates | UASTC to BC7 |

Each now has `shared()`, a `OnceLock` built on first use, and every decode path
takes it. Output is unchanged: `parity.rs` still agrees with the reference on
every fixture, level and target.

`cargo run --release --manifest-path tools/basis-cpp-oracle/Cargo.toml
--example speed`, which times a whole call per image on both sides (parse,
codebooks, decode) over every fixture, level and target, best of seven:

| target | before | after | reference | after / reference |
| --- | ---: | ---: | ---: | ---: |
| Bc1 | 86.4 ms | 15.3 ms | 14.3 ms | 1.07 |
| Bc3 | 89.7 ms | 17.6 ms | 15.6 ms | 1.13 |
| Bc7 | 191.3 ms | 13.0 ms | 8.1 ms | 1.61 |
| Astc | 48.8 ms | 27.1 ms | 20.3 ms | 1.33 |
| all eleven | 591.3 ms | 247.0 ms | 195.0 ms | 1.27 |

The other seven targets did not move and sit at 1.19-1.38x.

Under the fuzzer's own build (ASan and coverage, in WSL) on a 721-file local
corpus, `ktx2_transcode` went from 222 to 555 executions a second. A lower
`MAX_TEXELS` was measured first and rejected: 2^12 loses 407 edges of the
corpus's coverage and 2^10 loses 1,375, so the cost was never the image size.

What is left against the reference is a flat 1.2-1.4x on every target,
including those that were never slow, which points at the per-call part both
sides share rather than at any one converter. Not investigated.

### KTX2: Bit Reading, And Solid UASTC Blocks

2026-09-24, `draco-texture`, Windows, against the same vendored reference,
continuing the round above from its `1.27x`. Commits `437dc83e`, `b1704365`
and `c88311c7`. The `speed` example now reports ETC1S and UASTC separately:
a target is two different paths from the two codecs, and the combined figure
hid that ETC1S was already level while UASTC was `1.92x`.

**ETC1S: the Huffman decoder.** Every symbol was read a bit at a time, up to
sixteen single-bit reads with a table check after each, where the reference
resolves `cHuffmanFastLookupBits` bits in one lookup. A 1024-entry table of
symbol and length now does the same, built from the same canonical
assignment, with the bit-at-a-time walk kept for longer codes and for the gaps
a one-symbol table leaves. The bit reader stages 64 bits and refills with one
eight-byte load, the arrangement `zlite`'s DEFLATE decoder uses (DEFLATE and
Basis share the bit order, so its decode-table layout carries over). ETC1S
went from level with the reference to `0.71x`.

**UASTC: reading blocks, and not reading solid ones.** Callgrind on the large
UASTC fixture put the cost in `unpack_block` and in packing colours nothing
needed packed. 88% of that fixture's blocks are solid-colour. In order of
effect:

- a solid block is recognised from its first byte and written from its
  first 64 bits, colour and ETC hints, without a block description at all,
  as the reference's per-target solid paths do (BC4, BC5, EAC, ASTC void
  extent, BC7 mode 5/6, ETC1 from hints); this alone took UASTC from `1.07x`
  to `0.86x`
- other blocks read every field as one unaligned load out of a zero-padded
  copy, the reference's fast path made safe everywhere, instead of a byte
  loop and then a `u128` shift
- the ETC hints are read only by the ETC targets
- endpoint values live inline instead of a `Vec` per block, unquantization
  is a table built once, BC4 gathers its selectors in one word, and ASTC
  reverses weights with `u32::reverse_bits`

Result, best of seven, whole calls over every fixture, level and target:

| | before this round | after |
| --- | ---: | ---: |
| ETC1S, all targets | `~1.0x` | `0.71x` |
| UASTC, all targets | `1.92x` | `0.87x` |
| both codecs | `1.27x` | `0.74x` |

Every target is now level with the reference or faster; the slowest is BC7
from UASTC at `1.02-1.04x`. `parity.rs` agrees on all 346 images throughout,
and `ktx2_transcode` ran 200,000 and then 138,000 executions under ASan
without a finding.

Measured nulls on the way: an inline array instead of the per-block
`Vec` moved UASTC by the noise (`1.92x` to `1.83x`), as did the
unquantization table (`1.79x`), and zeroing the output buffer turned out not
to matter either. What did matter every time was something callgrind named,
which is the lesson this round keeps.

**Caveat.** The fixtures' UASTC blocks are mostly solid, so the solid path
weighs heavily in these ratios. A texture of busy detail spends its time in
the full unpack, which this round sped up but did not measure on its own.

### KTX2: The BC7 Block Writer

2026-09-24, `draco-texture`, the one target the round above left level with
the reference rather than ahead: BC7 from UASTC at `1.02-1.04x`.

Callgrind on the large UASTC fixture put 40% of the decode in `bc7.rs`,
inlined: about a thousand instructions a block to serialize a BC7 block,
because every one of its forty-odd fields went through a loop over the bytes
it touched. The writer now accumulates the block in one `u128`, a mask and a
shift per field, and hands back its sixteen bytes at the end. A value is cut
to its field's width, which the reference's `set_block_bits` asserts is
already true; `parity.rs` agrees on all 346 images.

BC7 from UASTC went from `1.02-1.04x` the reference's time to `0.91-0.94x`,
over three runs. `ktx2_transcode` ran 84,000 executions under ASan without a
finding.

### KTX2: Zstd, And Which Decoder

2026-09-24, `draco-texture`, Windows. The transcode rounds above exclude Zstd
supercompression: the vendored reference is built without it, so the harness
undoes it for both sides first. This round measured that part on its own,
over the four Zstd fixtures (3.2 MB decompressed), with every decoder's
output checked against C before timing. C zstd 1.5.6 is built from
`_refs/zstd` without its assembly Huffman loops, as Windows builds are.

| decoder | time against C | `unsafe` sites |
| --- | ---: | ---: |
| `ruzstd` 0.7.3 `StreamingDecoder` (what this crate used) | `4.49x` | ~35 |
| `ruzstd` 0.7.3 `FrameDecoder::decode_all` | `3.37x` | ~35 |
| `ruzstd` 0.9.0, either way | `4.39x` / `3.44x` | ~39 |
| `zrip` 0.8.8 one-shot | `1.49x` | ~50 |
| `zrip` 0.8.8 one-shot, `paranoid` | `1.70x` | 0 |
| `structured-zstd` 0.0.55 | `0.82x` | ~1100 |
| `libzstd-rs-sys` `33e9a500` (c2rust port) | `0.97x` | ~1000 |

**Landed:** the level is decoded with `decode_all`'s own frame loop, a block
at a time, each block's output appended to a growing vector. That is
`decode_all`'s speed -- 3.4 ms to 2.5 over the four fixtures -- without its
slice sized from the level's claimed length, which is the file's word. A
first version believed the claim up to 1024 times the compressed size and was
withdrawn before landing: Zstd can expand a few bytes into a whole block, so
any ratio is a guess, and at that one a 1 MB file could make a level reserve
1 GB.

**Rejected: `zrip`.** Its one-shot path is fast because it reserves from the
frame header's content size, up to 128 MiB, with an infallible `reserve`: a
few hostile bytes, and a browser tab gone. Its streaming decoder does not,
and measured only 10% faster than the block loop above (2.3 ms against 2.5),
which does not buy a three-month-old dependency on hostile input.

**Not taken: the two at C's speed.** `structured-zstd` and `libzstd-rs-sys`
match or beat C but carry about a thousand `unsafe` sites each, on a decoder
fed untrusted files, and are at 0.0.x and pre-release. Worth re-measuring
when either matures; `libzstd-rs-sys` is Trifecta's, whose `zlib-rs` took the
same road to C parity.

The comparison of the candidates was run from a scratch project that is not
in the repository. The part worth repeating -- this crate's `level_bytes`
against C zstd -- is `tools/zstd-bench`.

### Point Clouds On One Thread: Zeros Nobody Read, And Reads In A Row

2026-10-01, `draco-core` and `draco-io`, Windows 11, Ryzen AI 7 350 (four
full and four compact cores, 16 threads), the System allocator. The round ran
on `experiment/hilbert-point-order`, after its parallel point-cloud decode;
the changes below landed on their own, without that branch's
threads or order search. Every figure in the table is best-of against the
same tree before the round (`7802fd6c`, exported with `git archive` and built
with the same harness, toolchain and profile), and every pair was checked
equal before it was timed: the decoded attributes'
bytes, the encoded stream's bytes, the read cloud's bytes, the written file's
bytes. The harness is a scratch binary outside the repository that reads a
PLY with generic attributes and runs one stage on it at the web converter's
splat budget; profiles are `samply` with each sampled address symbolized by
`llvm-symbolizer` through its inline chain.

Clouds: `splat-742k` (742K points, 58 attributes), `splat-3.2m` (3.2M,
58), and three scans converted from GLB -- `scan-8m` (8.0M points, position
and colour), `scan-1.1m` (1.1M, plus normal), `scan-677k` (677K, plus normal).

What the profiles found, in order of what it bought:

| change | stage | before | after |
| --- | --- | ---: | ---: |
| PLY reader: an attribute's bytes written in place, not a `Vec` a point; carried properties kept in their declared type, not `f64` | read, scan-8m / splat-742k | `0.334` / `0.300 s` | `0.168` / `0.193 s` |
| PLY writer: no `Vec` a value; one write an entry | write, splat-742k | `1.980 s` | `0.236 s` |
| rANS run: one dependent read a symbol (a fused per-slot step), slot table in `u16` | decode, splat-742k | `0.391 s` | `0.347 s` |
| decoded symbols, portable attribute and dequantized target written where they land, not over a `resize` of zeros | decode, splat-742k (cumulative) | `0.406 s` | `0.321 s` |
| rANS write by reciprocal multiply instead of `div` | encode, splat-742k | `0.846 s` | `0.814 s` |
| symbol plan from 33 bit-length counts, not a list a chunk | encode, splat-742k (cumulative) | `0.876 s` | `0.717 s` |
| zigzag in the corrections' own buffer | encode, splat-742k (cumulative) | `0.846 s` | `0.662 s` |
| tagged values packed in an accumulator into a buffer of their size; delta corrections in one flat loop under wrap | encode, splat-742k / scan-8m (cumulative) | `0.844` / `0.713 s` | `0.554` / `0.500 s` |

The landed changes alone, against the tree before them, one thread, input
order, runs alternated with a pause before each, the same bytes out:

| | before | after |
| --- | ---: | ---: |
| encode, splat-742k | `0.812 s` | `0.527 s` (`-35%`) |
| decode, splat-742k | `0.298 s` | `0.231 s` (`-23%`) |
| encode, scan-8m | `0.648 s` | `0.445 s` (`-31%`) |
| decode, scan-8m | `0.362 s` | `0.336 s` (`-7%`) |

The C++ parity tests in `draco-cpp-test-bridge` -- every `parity_*` and
`decode_fingerprint`, against Draco 1.5.7 -- pass on the landed tree.

The common thread of the largest rows is memory the code wrote and nobody
read. On Windows an attribute-sized buffer comes straight from the system:
pages faulted in on first write -- already zeroed by the kernel -- a
`memset` of zeros on top from `resize`, and a release when it drops. A sixth
of a splat encode's samples and a seventh of its decode's sat in the kernel
before this round. The PLY reader and writer had the cheaper version of the
same habit, a small heap allocation per point or per value: 39% of reading a
scan was `ntdll`, and writing a splat made forty million of them.

The rANS run's step is the other kind of win. A symbol's decode read the slot's
id, then the symbol's entry -- the second read waiting on the first, on the
chain every symbol waits on. A step per slot, `prob | (slot - cum_prob) << 16`,
makes it one read; the id is still read, off the chain. It needs both halves
in 16 bits, so it is built for precisions up to 16 and only for a run of half
a table or more. The scans' positions code at 18-19 bits over ~64K symbols,
where the table is the cost: the state picks a slot uniformly, so the read
lands anywhere in it, and `u16` instead of `u32` is what moved them.

**Tried and not kept.**

- A branchless refill, the byte count taken from the state's leading zeros:
  flat on the splat. The refill branch predicts.
- A `u64` step for precisions past 16 bits: **+26%** on scan-8m, the table
  doubling where it needed to halve.
- The wrap transform's delta reconstruction with the clamp taken off the
  chain and a one-component run carried in a register: `-20.9%` against
  `-20.8%` on the splat, the others inside the spread. The loop was already
  at about 3.6 cycles a value. Kept on `probe/delta-run-unclamped`.

**Correctness, beside the timing.** Each change carries a test holding the new
path to the old one, seen red once with the new path broken: every rANS run
form against the per-symbol decode; the reciprocal write against the division
at every precision 12-20; the bit packer against `EncoderBuffer`'s writer; the flat delta run and the built
dequantization target against their per-entry forms; a PLY's carried
properties byte-identical from text, little- and big-endian bodies; every
fixed-width vertex property read back from all three encodings -- the
big-endian write had been tested by its point count only, and passed with
positions in the wrong byte order.

### rANS Buckets For The Fine Slot Tables

2026-10-02, same machine and harness as the round above, one thread, against
the tree before, runs alternated with a pause before each. A
stream at 18-20 bits of precision -- most lidar captures' positions -- is past
what the fused steps can hold, so each symbol reads a slot table of 512 KiB to
4 MiB at a slot the state picks uniformly. 4096 buckets summarize it in 32 KB:
a bucket one symbol owns gives that symbol's whole step in one read from L1,
a shared one reads the slot table as before.

Whether that pays turns on where the slot table sits and on the stream's
shape, and the decoder can ask neither. The rule -- buckets past 512 KiB of
slots, or from two thirds of them owned -- was the one with the smallest
worst case over sweeps of owned share and shape on Zen 3, 4 and 5, Ice Lake,
Neoverse N2 and Apple M1, taken on `experiment/hilbert-point-order` (its log,
"The Bucket Rule On Seven Processors"): at most 17% slower than the faster
form anywhere, where a rule at 1 MiB and three quarters lost up to 72% on N2.

| capture | slot table, owned | before | after |
| --- | --- | ---: | ---: |
| rotating lidar, 13.2M points | 2 MiB, 90% | `0.585 s` | `0.367 s` (`-37%`) |
| airborne, 10.7M | 2 MiB, 77% | `0.853 s` | `0.719 s` (`-16%`) |
| airborne, 29.4M | 1 MiB, 84% | `1.868 s` | `1.702 s` (`-9%`) |

The splat, a terrestrial scan with no stream past 16 bits, and scan-8m in scan
order -- 512 KiB owned by half, which the rule leaves on the slot table --
decode within 1% of before. Every decode read back the same symbols; the C++
parity tests pass.

### Two Attributes' rANS Runs In One Loop

2026-10-02, same machine and harness, one thread, against the tree before,
runs alternated with a pause before each. A raw rANS run is one dependent
chain: each state comes from the one before, and every symbol waits on it.
Two attributes' runs are two chains, and in one loop the core works on both
at once; on eight splat-like streams in a microbenchmark the stage went from
4.4 ns a symbol, stream by stream, to 2.3 paired, and four at a time was
slower again (3.0), out of registers. The paired loop's refill is branchless
while four bytes remain -- with two chains a mispredicted refill stalls both.

The loop runs on the fused steps, so a pair is two consecutive attributes
whose raw symbols are at most 11 bits wide: a splat's attributes, a scan's
normals and colours, never a fine position stream. The first attribute's
stream is stepped over without decoding it to find where the second's
starts, both runs are decoded together, and each attribute's decode then
takes its symbols and steps over its own. The second stream is read through
a buffer forked after the first was charged for, whose charges become the
decode's, so the allocation budget and the admitted values end where the
one-after-the-other decode leaves them; anything that does not pair, or
fails, puts the budget back and decodes one after the other as before.

| cloud | before | after |
| --- | ---: | ---: |
| splat, 742K points, 58 attributes | `0.234 s` | `0.190 s` (`-19%`) |
| splat, 3.2M, 58 | `1.186 s` | `0.998 s` (`-16%`) |
| splat, 1.1M, 58 | `0.711 s` | `0.574 s` (`-19%`) |
| scan with normals, 1.1M | `0.072 s` | `0.067 s` (`-7%`) |

The scan of position and colour only and the three lidar captures, whose
time goes to one wide position stream, are within 1%. The decode's peak heap
is the same on all of them. A test holds the pairs to the decode without
them -- every value, and the budget where it ends -- on a whole stream and on
forty damaged and four cut-short ones, and fails with the budget's hand-over
or the symbols' order broken.

### The Point Order Search, On One Thread

2026-10-02, same machine, one thread, against the tree before. The order
search developed with the threaded encoder, `set_point_order_search`, is
brought over without the threads: it strings the points along a Hilbert curve
over the positions, repairs the curve in blocks of 8192 points where the other
attributes disagree with the positions -- a stretch is reversed when that
lowers the estimated bits of the steps, `log2(1 + |delta|)` over the position
and the dearest attribute columns -- and writes whichever of the input, the
curve and the repair the symbol coder's own plan prices lowest on a sample,
by a 1% margin. The blocks are independent, so the search runs on the
calling thread and writes the same order on any number; its tests drive it
on several.

`set_spatial_point_order` moves from its Morton curve to the same Hilbert
curve. Measured first, behind a switch that is not kept
(`probe/morton-vs-hilbert`, `spatial_curve_probe.rs`): best of three, the
arms rotated and a pause before each run, the curve's own cost taken on an
encode of the positions alone.

| cloud | Hilbert against Morton | encode, Morton -> Hilbert | the curve alone, Morton / Hilbert |
| --- | ---: | ---: | ---: |
| splat, 742K points, 58 attributes | `-1.03%` | `0.603 -> 0.608 s` | `+35 / +40 ms` |
| splat, 1.9M, 58 | `-0.35%` | `2.014 -> 1.992 s` | `+117 / +122 ms` |
| splat, 3.2M, 58 | `-0.44%` | `3.847 -> 3.831 s` | `+202 / +211 ms` |
| photogrammetry scan, 8.0M | `-1.82%` | `0.824 -> 0.801 s` | `+371 / +352 ms` |
| photogrammetry scan, 676K | `-3.31%` | `0.102 -> 0.099 s` | `+32 / +31 ms` |
| photogrammetry scan, 1.1M | `-2.30%` | `0.166 -> 0.166 s` | `+57 / +55 ms` |
| scan in scan order, 2.2M | `-4.04%` | `0.242 -> 0.244 s` | `+102 / +99 ms` |
| rotating lidar, 121K | `-1.17%` | `0.013 -> 0.013 s` | `+6 / +5 ms` |
| airborne lidar, 10.7M | `-3.19%` | `1.835 -> 1.776 s` | `+715 / +678 ms` |

Smaller on every cloud for the same time, and the decode times match. The
Morton curve is not kept as an oracle: the Hilbert tests already hold a
stronger property, every cell visited once and every step to a face
neighbour.

The search, through the public encoder at the web converter's budget
(positions 16 bits, harmonics 6, other floats 8), the prediction search on,
speed 5, every stream decoded and compared with the file-order one as a set
of points. Sizes are against the Hilbert spatial order; times are the same
best of three:

| cloud | file order | search | encode, file -> search |
| --- | ---: | ---: | ---: |
| splat, 742K points, 58 attributes | `+12.9%` | `-11.9%` | `0.49 -> 1.40 s` |
| splat, 1.9M, 58 | `+11.1%` | `-4.5%` | `1.27 -> 3.82 s` |
| splat, 3.2M, 58 | `+11.0%` | `-4.2%` | `2.12 -> 6.54 s` |
| photogrammetry scan, 8.0M | `+48.7%` | `-8.5%` | `0.44 -> 2.49 s` |
| photogrammetry scan, 676K | `+1.5%` | `-8.7%` | `0.06 -> 0.35 s` |
| photogrammetry scan, 1.1M | `-3.5%` | `-8.9%` | `0.10 -> 0.50 s` |
| airborne lidar, 10.7M | `+13.5%` | `-8.4%` | `1.19 -> 5.92 s` |
| scan in scan order, 2.2M | `-22.0%` | `-22.0%`, input kept | `0.13 -> 0.37 s` |
| rotating lidar, 121K | `-7.6%` | `-7.6%`, input kept | `0.01 -> 0.03 s` |

The two clouds already in their scan order come out byte for byte as without
the option, where the spatial order makes them 8% and 28% larger. The effort
follows `encoding_speed`; on the 742K splat (speed 5 the best of three, the
others one run each):

| speed | against the spatial order | encode |
| ---: | ---: | ---: |
| 8 | `-6.8%` | `1.23 s` |
| 5 | `-11.9%` | `1.40 s` |
| 3 | `-16.5%` | `2.40 s` |
| 0 | `-19.8%` | `4.90 s` |

Off by default. On one thread the search is three to six times the encode
in file order at the default speed; the threads that take most of that back
are the next step. Upstream's decoder reads a searched stream as the same set
of points (`parity_point_cloud_options.rs`).

A searched stream decodes slower than the spatial one on the two larger
splats, `0.539 -> 0.640 s` and `0.864 -> 1.033 s` (+19%, +20%), and on the
airborne capture `0.945 -> 1.033 s` (+9%); the rest are within noise. The
decoder is not what changed: the encoder picks each attribute's schemes by
size, and in the searched order the compact ones are the slower to decode.
Timed attribute by attribute (`probe/searched-decode-slowdown`) on the 1.9M
splat, `0.545 -> 0.644 s`, the attribute loop accounts for all of it, `423 ->
523 ms`: in the spatial order the prediction search writes 41 of the
harmonics' columns as they are (`PREDICTION_NONE`), and in the searched order
neighbours agree well enough that differencing them is smaller, so all 41
are `Difference` -- and undoing a difference is a pass of its own, 2.3 ms on
1.9M values (1.2 ns a value, an add, a wrap and a select on the value before),
against 1.0 ms for a column read as it is. On the airborne capture one column
goes the same way, and the colours go from the tagged scheme to raw rANS at 7
and 8 bits, which on that stream decodes slower too. Taken by
[Undoing A Difference As A Sum](#undoing-a-difference-as-a-sum).

### Undoing A Difference As A Sum

2026-10-02, same machine, one thread, against the tree before. Each value of
a differenced attribute is the one before it plus its correction, clamped and
wrapped into the attribute's range, so the run is one dependent chain. Two
attempts at shortening it, each timed by decoding the same streams in both
builds, best of seven, the builds alternated three times with a pause before
each run, the decoded values hashed and equal:

**Two selects, null.** When every correction is under the range's span --
what an encoder writes -- and the first value is in range, the clamp is the
identity on every step, and the step is an add and two selects. Every stream
decoded within 1% of before: the compiler already kept the general step's
chain about that short, and a microbenchmark that said 1.9x was measuring its
own branches.

**A modular sum, landed.** Under the same conditions each step's one wrap is
a reduction modulo the span, so a value is `min + ((v0 - min + the
corrections since) mod span)`. A quantized attribute is stretched over
`0..=2^bits - 1`, so its span is a power of two and the reduction is the low
bits of a wrapping sum: the chain is the add alone, the mask off it. A
vectorized pass checks the conditions; any stream that fails them, and any
span that is not a power of two, takes the general step as before.

| stream | before | after |
| --- | ---: | ---: |
| splat, 742K, searched order | `0.243 s` | `0.204 s` (`-16%`) |
| splat, 742K, spatial order | `0.241 s` | `0.202 s` (`-16%`) |
| splat, 1.9M, searched | `0.646 s` | `0.544 s` (`-16%`) |
| splat, 1.9M, spatial | `0.545 s` | `0.514 s` (`-6%`) |
| splat, 3.2M, searched | `1.043 s` | `0.869 s` (`-17%`) |
| splat, 3.2M, spatial | `0.899 s` | `0.850 s` (`-5%`) |
| photogrammetry scan, 8.0M, searched / spatial | `0.295 / 0.291 s` | `0.280 / 0.275 s` (`-5%`) |
| airborne lidar, 10.7M, searched / spatial | `0.719 / 0.683 s` | `0.686 / 0.661 s` (`-5% / -3%`) |

What the searched order cost on decode drops from 19-20% on the larger
splats to 6% and 2%, and from 9% to 4% on the airborne capture. A test holds
the run to the step-by-step result over one to four components, spans at the
edges of `i32`, spans that are not powers of two and corrections of any size,
counting both paths; it fails with the mask dropped.

### Three Shorter Sums, All Null

2026-10-02, same machine and harness: ten streams -- the splats and the
captures above, searched and spatial -- best of seven, the builds alternated
three times with a pause before each run, the decoded values hashed equal.
After the modular sum a one-component differenced column is a vectorized pass
checking the corrections and a sum pass, one add a value; the searched 1.9M
splat still decoded 28 ms behind the spatial one, 24 of them in the 41
columns that moved to `Difference` (timed per attribute,
`probe/searched-decode-slowdown`). Three ways to shorten the sum
(`probe/difference-sum-variants`):

| variant | splats | captures |
| --- | ---: | ---: |
| eight lanes, each starting at the sum of those before it, run in one loop | `+1% to +2%` | `0 to -1%` |
| blocks of eight, each block's running sums off the chain, one add a block on it | `-0.5% to +1%` | `+-1%` |
| one pass, each correction checked as it is read, the general step from the first out of bounds | `+0.3% to +1.8%` | `+-0.5%` |

The add is not what the column costs any more; the passes are. Lanes read
eight streams at once, and the checking pass is cheaper vectorized on its own
than as a branch in the sum.

### The Encoder On Threads

Re-measured in one run for the release: see
[Threads, Re-Measured For 2.3.0](#threads-re-measured-for-230).

2026-10-02, same machine (16 threads). The threaded encoder developed on the
experiment branch is brought over: `EncoderOptions::set_threads` (`0` is the
machine's up to sixteen, `1` the default), a sequential point cloud's attributes
encoded side by side into buffers of their own appended in order, and an
attribute of `2^20` values or more cutting its own passes -- quantization, the
gather, the wrap transform's bounds and corrections, the zigzag, the symbol
plan -- into pieces of `2^16`, whose integer results are combined in order.
Only the rANS write stays one chain. The order search and the spatial curve
take the same threads. Every count writes the same bytes; a test encodes a
cloud large enough for the passes to cut on 1, 2, 7, 16 and the machine's
threads and compares, and fails with one piece of the threaded bounds dropped.

At the web converter's budget, speed 5, best of three with a pause before each
run, seconds:

| cloud | order | 1 | 2 | 4 | 8 | 16 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| splat, 742K, 58 attributes | spatial | `0.559` | `0.339` | `0.310` | `0.286` | `0.246` |
| | search | `1.946` | `1.116` | `0.750` | `0.541` | `0.423` |
| splat, 1.9M | spatial | `2.280` | `1.511` | `1.099` | `0.738` | `0.584` |
| | search | `4.610` | `2.188` | `1.622` | `1.418` | `1.050` |
| splat, 3.2M | spatial | `4.352` | `3.154` | `2.021` | `1.324` | `0.996` |
| | search | `6.126` | `3.824` | `2.617` | `1.878` | `1.684` |
| photogrammetry scan, 8.0M, 2 attributes | spatial | `0.789` | `0.515` | `0.389` | `0.324` | `0.307` |
| | search | `2.538` | `1.574` | `1.043` | `0.846` | `0.730` |
| airborne lidar, 10.7M, 7 attributes | spatial | `1.720` | `1.025` | `0.774` | `0.683` | `0.600` |
| | search | `5.286` | `3.075` | `2.097` | `1.746` | `1.444` |

On sixteen threads the searched encode costs less than the spatial one did on
one. The one-thread column ran last in a long run and reads high: against the
tree before, alternated three times, best of five, one thread is 2.8% to 3.9%
faster, not slower (the gather writes into its buffer instead of pushing), and
the bytes are the tree before's.

### The Decoder On Threads

Re-measured in one run for the release: see
[Threads, Re-Measured For 2.3.0](#threads-re-measured-for-230).

2026-10-02, same machine. The threaded point-cloud decoder from the
experiment branch: `PointCloudDecoder::set_threads` (`0` is the machine's up
to sixteen, `1` the default). The streams of a 2.0 sequential cloud lie end to end
with no table of where each starts, so the calling thread walks them, stepping
over each raw stream and decoding in place the few it cannot step over, and
hands each stretch to a worker as a job with a buffer of its own; workers take
two jobs at a time and decode their symbols in one loop. The pieces draw on one
allocation budget and one allowance of admitted values, shared counters the
stream charges once they are done, so a decode on threads is bounded as one in
order is. Dequantization and the octahedral normals run one attribute a
thread. Anything that goes wrong puts the position and the budget back and
decodes in order, which reports the error.

On one thread the side-by-side decode was 1% to 2.5% slower than the decode in
order with its pairs, which the tree before had: each job decodes into a cloud
and a buffer of its own. One thread, and WebAssembly, so keep the decode in
order; the jobs run only on two or more. Against the tree before, alternated
three times, best of seven, the one-thread decode is then within -0.3% to
+1.0%, the airborne capture +1.3% and +1.6%, the values the same.

Best of five, seconds; the one-thread column ran last in a long run and reads
high (`0.712` against `0.519` for the 1.9M splat in the alternated runs):

| stream | 1 | 2 | 4 | 8 | 16 |
| --- | ---: | ---: | ---: | ---: | ---: |
| splat, 742K, spatial order | `0.288` | `0.161` | `0.105` | `0.069` | `0.058` |
| splat, 1.9M, spatial | `0.712` | `0.422` | `0.246` | `0.156` | `0.140` |
| splat, 3.2M, spatial | `1.170` | `0.675` | `0.408` | `0.261` | `0.217` |
| photogrammetry scan, 8.0M, 2 attributes | `0.394` | `0.268` | `0.262` | `0.262` | `0.262` |
| airborne lidar, 10.7M, 7 attributes | `0.924` | `0.549` | `0.468` | `0.433` | `0.459` |

Against the alternated one-thread figures, sixteen threads decode the splats
3.5 to 4.0 times faster and the lidar capture 1.6 times; the scan's two
attributes leave one chain, the position's, and gain nothing. The tests decode
streams of every synthetic shape and damaged and constant-heavy ones on 1, 2, 4,
5, 12 and 16 threads against the decode in order, and the pairs of the decode
in order against the decode without them, budget included; the latter fail with
the budget's hand-over dropped.

### The KD-Tree Walk On One Row

2026-10-04, callgrind in WSL, Rust only. The KD-tree decoder kept a base row
and a levels row for every depth of its walk, `dimension` values each, and the
tree goes `32 * dimension` levels deep. Growing the rows with the walk kept a
header from sizing them, but a stream that walks the whole depth still paid
the square of the dimension. Three equal points of 255 components encode to
1,062 bytes and made the decode ask for 33,415,300 bytes. With 2048 components
the stream is about 8 KB and the rows about 1 GB.

A split at depth `d` raises one level in its own row, and the row of `d + 1`
is that row with one base bit set. The walk now keeps one row and logs each
split with its depth, its axis, the old level and the old base. Reaching a node
at depth `t` undoes the splits deeper than `t` and the base bit of the last
split at `t`. This works because the depths on the walk's stack strictly increase
towards its top. Every entry still in the log is a level raised in the
current row, so there are at most `32 * dimension` of them at 16 bytes each,
next to the row's `2 * dimension` values. A split writes two values instead of
copying two rows.

The first version logged two 24-byte entries per split and was slower by 3.4%
to 6.5%. One 16-byte entry per split brought it to +0.8% to +4.7%. Two more
things were in the remainder. Splitting the row gave the levels a length of
`row.len() - dimension`, so the leaf loop checked the base, the levels and the
output point against three different bounds. Narrowing the levels to
`dimension` restored the shared bound. Separately, the rewritten walk tipped
the inliner against `FoldedBit32Decoder::decode_least_significant_bits32`, and
the call cost about 550,000 instructions at level 6. It now carries
`#[inline]`.

That version did fewer instructions everywhere, but the clock disagreed for
three components: best of 200 decodes, level 2 took 2.3% longer and level 6
2.6%, slower in every round. The walk read the top of the log and branched on
it at every node. The depths on the stack in fact strictly increase, so a node
at the current depth is always the second half of the split just made, and its
row needs nothing undone. Skipping the log for it brought both within noise.

One decode, instructions, generated cloud of `bits`-bit values:

| level | dimension | points | bits | before | after | |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 3 | 50,000 | 14 | `19,906,738` | `18,980,508` | `-4.7%` |
| 2 | 3 | 50,000 | 14 | `23,020,135` | `22,058,073` | `-4.2%` |
| 6 | 3 | 50,000 | 14 | `24,994,210` | `24,284,023` | `-2.8%` |
| 4 | 6 | 20,000 | 12 | `12,397,058` | `11,901,887` | `-4.0%` |
| 2 | 64 | 2,000 | 16 | `8,075,702` | `7,766,385` | `-3.8%` |

Best of 200 decodes in WSL, the builds alternated over three rounds. The
reference build itself moved by 1% to 4% between rounds:

| level | dimension | points | before | after | |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 3 | 50,000 | `928 us` | `915 us` | `-1.4%` |
| 2 | 3 | 50,000 | `1,096 us` | `1,102 us` | `+0.5%` |
| 6 | 3 | 50,000 | `1,139 us` | `1,147 us` | `+0.7%` |
| 4 | 6 | 20,000 | `537 us` | `520 us` | `-3.1%` |
| 2 | 64 | 2,000 | `254 us` | `229 us` | `-9.6%` |

The output hashes match. A probe decoded 2,400 generated streams over every
level, dimensions 1 to 100 and four point shapes, plus 30 damaged copies of
each, 74,400 decodes in all, with both builds. Every result, the error
or the decoded values, was byte-identical, and the same probe disagreed on
24,000 of them with the undo condition off by one.

### Threads, Re-Measured For 2.3.0

2026-10-04, same laptop (16 hardware threads), the tree released as
draco-core 2.3.0. The two rounds above that introduced threads took their
figures from different runs: the one-thread column of
[The Decoder On Threads](#the-decoder-on-threads) ran last in a long run and
reads high, the changelog draft took its one-thread decode from an
alternated run instead, and the lidar decode on 16 threads appeared as
`0.41 s` in one place and `0.459 s` in another. This round measures every
cell in one run so the release notes quote one source.

`pcprof` built against the release tree, speed 5, spatial point order,
prediction search on, best of 3 encodes and 5 decodes per cell, a 2 s pause
after each. Every thread count ran twice, ascending and then descending, and
the table keeps the better of the two, so neither end of the sweep always
runs first after a pause. The stream hash and the decoded hash are the same at
every thread count. Seconds:

| cloud | | 1 | 2 | 4 | 8 | 16 | 16 vs 1 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| splat, 742K, 58 attributes | encode | `0.579` | `0.357` | `0.252` | `0.208` | `0.196` | `3.0x` |
| | decode | `0.209` | `0.096` | `0.069` | `0.055` | `0.052` | `4.0x` |
| splat, 3.2M | encode | `3.412` | `2.359` | `1.713` | `1.245` | `0.999` | `3.4x` |
| | decode | `0.887` | `0.448` | `0.346` | `0.279` | `0.269` | `3.3x` |
| airborne lidar, 10.7M, 7 attributes | encode | `1.660` | `1.026` | `0.707` | `0.674` | `0.605` | `2.7x` |
| | decode | `0.685` | `0.384` | `0.348` | `0.333` | `0.329` | `2.1x` |

Against the earlier tables, on 16 threads: the 742K splat encodes in
`0.196 s` against `0.246 s`, the 3.2M splat and the lidar capture encode where
they did (`0.999` against `0.996`, `0.605` against `0.600`). The one-thread
encode of the 3.2M splat is `3.41 s` where the long run read `4.35 s`, which
is most of why its speed-up reads 3.4x here and 4.4x there. Decoding, the
742K splat takes `0.052 s` against `0.058 s` and the lidar capture `0.329 s`
against `0.459 s`, but the 3.2M splat takes `0.269 s` against `0.217 s`. It
is faster than before on 2 and 4 threads and slower on 8 and 16, which was not
looked into. Two threads
decode more than twice as fast as one on both splats: one thread decodes in
order, two or more take the job path with the pairs on each worker. The searched
order was not re-measured here, so the release notes no longer quote its
3.5x to 4.6x.

### glTF Primitives Side By Side

2026-10-05, same laptop, draco-gltf. Inside one EdgeBreaker mesh the
connectivity decodes as one chain and is most of the time, so threads there
cannot buy much. The primitives of a glTF scene are separate Draco streams
with nothing between them, so `Import::read_primitives` decodes them side by
side on `ImportOptions::draco_decode_threads`, each on one thread, and
`decompress_in_place` takes them in batches of that many. Results come back in
the order asked, and a failure reports the first failing primitive in that
order, as a loop would.

`primbench` in the scratchpad, release build, best of five over two sweeps in
opposite directions. "Loop" is a `read_primitive` per primitive on the same
import. Milliseconds:

| scene | primitives | loop | 1 | 2 | 4 | 8 | 16 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| city scene, Draco by this crate | 61 | `194` | `191` | `119` | `76` | `56` | `64` |
| car model, Draco by this crate | 81 | `159` | `161` | `97` | `64` | `56` | `58` |
| VirtualCity, Draco by glTF-Transform | 167 | `54.5` | `3.8` | `2.4` | `2.0` | `1.9` | `1.8` |
| BrainStem, Draco by glTF-Transform | 59 | `17.6` | `13.1` | `6.9` | `4.0` | `3.7` | `3.8` |

The two small scenes are faster on one thread already. `read_primitive`
validates the whole document on every call, so a loop over N primitives
validates it N times, and on VirtualCity that was most of the loop's time.
`read_primitives` validates once. A document that fails is left to each Draco
primitive to validate again, so the error lands where the loop would have met
it. On the two large scenes 8 threads read 2.9 and 3.5 times faster than the
loop, and 16 is no better than 8 on this machine's 8 cores.

The outputs were compared with `==` on every iteration. The tests hold
`read_primitives` to the loop on 24 primitives in reverse order with one
repeated, on 1, 2, 4 and the machine's threads, the first failure in order
under a face ceiling, and `decompress_in_place` to the same bytes on every
count. Without the sort by index the first and last of those fail.

### WASM Decode Against Upstream's: An i128 Nobody Priced

2026-10-09, same laptop, Node 24.21. `drc-wasm` built with `read` alone (the
set `draco_decoder_gltf.wasm` carries, see `web/README.md`) against upstream
1.5.7-100's prebuilt glTF and full decoders, all arms in one process, order
rotated per round, 7-9 rounds. Each arm does what three.js's DRACOLoader does:
decode, then copy the indices and every attribute out to typed arrays. Every
arm's indices and attributes were compared bit for bit before anything was
timed, on all nine fixtures. A second copy of the same build was loaded as an
arm of its own; its median sat within 7% of the first on every file, which is
this harness's floor.

Before: upstream ahead by 8-16% on every mesh with a predicted attribute
(bunny with normals 13.6 against 15.7 ms, grid 1025^2 435 against 483, its
valence encoding 521 against 630), level on position-only meshes, behind on a
sequential stream (5.9 against 2.4) and on tiny meshes, where its per-call
cost dominates. Natively the same files decode level or slightly faster than
C++, so the deficit was the WASM path.

`node --cpu-prof` on a build with names kept put 6.3% of a valence-grid decode
in `__multi3`, called from the geometric normal predictor: the decoder summed
the fan's cross products and divided in `i128`, which wasm32 has no
instruction for. The encoder and upstream wrap in `i64`. `7ea61d30` makes the
decoder do the same, which also fixes a real divergence: past `i64` the old
decoder predicted a different normal from the one the encoder subtracted.

| file | upstream | before | after |
| --- | ---: | ---: | ---: |
| bunny_cpp | `13.2` | `16.0` | `11.7` |
| bunny_gltf | `14.6` | `16.1` | `12.2` |
| grid 1025^2, standard | `411` | `489` | `372` |
| grid 1025^2, valence | `501` | `619` | `498` |

Milliseconds, medians. Also measured, and not kept:

- **`wasm-opt -Oz --converge`** (what `build-tool` runs) against no `wasm-opt`
  at all: the unoptimised module is 3-3.5% faster and 30% larger raw. `-O3`
  instead of `-Oz` is `-Oz` within the floor. `diagnostic`.
- **The first decode** in a fresh process stays behind: bunny 35 against 28 ms,
  grid 609 against 544, while every later call is ahead. Instantiating a
  second instance from the already-warm module splits it: on the grid about
  50-65 ms of the first call is memory growth (upstream's: ~35) and ~170 ms is
  code still on V8's baseline tier (upstream's: ~100). WebAssembly has no
  on-stack replacement, so a pass that loops over the whole mesh inside one
  call runs that call on baseline code. `probe/wasm-symbol-runs` walks the
  EdgeBreaker symbols in `#[inline(never)]` runs of 4096: that loop's own
  first-call surcharge in the profile fell from +73 to +12 ms and the total did
  not move (609 against 613, 7 processes) -- the surcharge is spread over every
  whole-mesh pass, `decode_attributes` and its inlined helpers the largest.
  `null`.
- **16 MiB initial memory** (`--initial-memory`, upstream's own figure, ours
  is 1 MiB): first decode within a millisecond on bunny, lamp and the
  position-only bunny. `null`.
- **Module load in Node** reads 16 ms against upstream's 5. It is not the
  module: wasm-bindgen's loader evaluates `typeof Response`, and Node's first
  touch of that global loads its fetch implementation, ~17 ms. Compiling and
  instantiating the module itself take ~1.5 ms. A browser does not pay it.
  `diagnostic`.

The harness (`arms.mjs`, `bench.mjs`, `cold.mjs`, `memtest.mjs`) lived in the
session scratchpad and is not committed.

### WASM Decode, Second Pass: The Position Table, And A Fairer Cold Start

2026-10-09, same harness and machine as the round above, continuing from
`7ea61d30`. Medians, milliseconds, every arm's output compared bit for bit.

- **The normal predictor's positions, resolved up front** (`bd3ff814`,
  `landed`). The per-vertex cache was filled on demand, with a filled-yet test
  on every read and, on a miss, the data-id/point-id/entry chain plus a
  data-type match per component. Filling it in one pass, reading three
  adjacent `int32` directly: bunny 11.9 -> 10.2, bunny_gltf 12.0 -> 10.8,
  grid 367 -> 325, valence grid 497 -> 452. Lamp, which has no geometric
  normals, did not move.
- **A mapped `Float32` attribute read a value at a time** (`39f11d2d`,
  `landed`). `read_f32s`'s packed path needed an identity mapping, which an
  EdgeBreaker mesh's attributes never have. 1-3% on five files, each inside the
  per-file floor and all in the same direction; the profile put the function
  at ~3%.
- **`+simd128`** (`null`). Same build with SIMD enabled and `wasm-opt
  --enable-simd`: within 1% everywhere. Nothing on the decode path
  auto-vectorises; it would only narrow the browsers served.
- **Constrained multi-parallelogram with the component count fixed at 3**
  (`null`, `probe/cmp-const-components`). The per-entry pass moved into a
  `const N` function called with 3 for positions: valence grid 449 against
  451. The scheme's time is the fan walk over the corner table, not the
  per-component arithmetic.

The first-call comparison in the round above was not like for like.
`--no-wasm-lazy-compilation` with a synchronous compile moves ~4.7 ms of
car's 5.4 ms first decode into the compile: ours is compiled lazily on first
call, while upstream's module pays most of its compile inside instantiation
(its "load" was 4.7 ms to our ~2). Counting load and first decode together,
and touching Node's `Response` before the clock for both:

| file | upstream | ours |
| --- | ---: | ---: |
| car | `7.0` | `7.3` |
| lamp | `14.5` | `15.8` |
| bunny_gltf | `32.7` | `34.7` |
| grid 1025^2 | `538` | `549` |

So a cold page pays 2-9% more than upstream's, and every later decode
25-40% less. What is left of the cold gap is baseline-tier compile and
execution of more code than upstream touches; shrinking it is a trade against
the warm figures, not a free change. `diagnostic`.

Measured beside the above and not followed: the profile of the valence grid
with `MeshDecoder`'s helpers kept out of line puts `make_attribute_corner_table`
at 6.9%, `assign_edgebreaker_points_to_corners` at 6.1% and the
prediction-degree traversal at 14.5% with its priority closure. All three are
line-for-line ports of upstream's passes; V8 reports no positions inside a
wasm function, so finding what within them costs more than upstream's needs a
native line-level profile.

### The WASM Gap, Read Against Instruction Counts

2026-10-09, after `63f79ead`. The native line-level profile the round above
asked for: callgrind in the WSL stand, `decode_drc` built from this tree with
line tables against `decode_drc_cpp_g` (pristine 1.5.7, `-O3 -g`), one decode
as the difference of a 1- and a 0-iteration run. A 257^2 displaced grid with
normals, encoded by upstream's encoder at `-cl 10` (valence) and `-cl 7`:

| file | Rust | C++ | Rust / C++ | WASM time, ours / upstream's |
| --- | ---: | ---: | ---: | ---: |
| valence | `320.0M` | `357.2M` | `0.90` | `0.89` (1025^2 grid) |
| standard | `233.7M` | `291.8M` | `0.80` | `0.77` (1025^2 grid) |

The WASM ratios now track the instruction ratios, so after the two rounds above
there is no WASM-specific cost left in the decode: what remains is work, and
the same work natively. By stage the Rust side is at or under C++ everywhere --
normals ~70M against ~106M (54M of upstream's is `ConvertValue`), the
prediction-degree traversal 37.2M against 37.9M. That traversal is the stage
with no margin, and its lines are flat: ~7M in `Vec` push/pop of the priority
stacks and the output arrays, 1-4M each in slice and `Option` checks, nothing
else over 1M across 131K faces. It is a line-for-line port of
`MaxPredictionDegreeTraverser`, which pays the same `std::vector` costs, so
moving it needs a different structure for the traversal rather than a cheaper
line. `diagnostic`.

`PointAttribute::init`'s unchecked `num_attribute_values * byte_stride`, raised
while bounding `read_f32s`, was checked for reach: every decoder path sizes an
attribute through `try_init` or `init_deferred`, both checked, and the
unchecked `init` is called only from tests and from `KeyframeAnimation`, whose
counts come from slices the caller already holds.

### The Same Lookups, On The Encoder And In The UV Predictor

2026-10-09. The decoder's three findings searched for on the encoder side:
no `i128`/`u128` arithmetic anywhere outside `point_order.rs`'s byte masks;
the lazy filled-yet position cache the decoder dropped in `bd3ff814` still in
the normal encoder; and the portable texture-coordinate predictor, shared by
both sides, reading three positions per prediction through the point map, the
attribute mapping and a per-component type match. Both now resolve their
positions once per pass (`ebf832bc`, `c9771b5d`, `landed`).

Callgrind in the WSL stand, one operation. A 257^2 grid with positions,
normals and UVs; decoded from upstream's `-cl 7` encoding, and encoded by a
driver that quantizes every attribute (11/10/8 bits) -- `encode_drc` quantizes
only attributes 0 and 1, which leaves the UVs unquantized and the predictor
unselected:

| operation | before | UV table | + normal table |
| --- | ---: | ---: | ---: |
| decode cl7 | `354.4M` | `332.2M` | -- |
| encode speed 3 | `552.4M` | `529.6M` | `516.7M` (-6.5%) |
| encode speed 0 | `933.8M` | `911.1M` | `898.1M` (-3.8%) |
| encode speed 5 | `381.6M` | `381.6M` | -- (neither predictor) |

The encoder's output was compared byte for byte before and after at speeds 0,
3, 5, 7 and 10. In `drc-wasm` the cl7 decode went from 25.7 to 23.7 ms
(upstream's: 30.5). Nothing else of the pattern is left on the encode path: at
speed 5 the largest attribute cost is `mapped_index`, once per corner per
attribute, which upstream pays the same way.

### glTF Scenes Against three.js: Validation, JSON, Allocator

2026-10-09. A scene read whole -- gltf-wasm as the converter calls it, against
three.js r170's GLTFLoader + DRACOLoader driving upstream's
`draco_decoder_gltf.wasm` -- on seven Khronos sample models and
`bun_zipper.glb`, every attribute and index compared before timing. Ours was
ahead on all but VirtualCity, 167 Draco primitives averaging 566 bytes, where
it read 1.34-1.43x slower. What followed, by verdict:

- **The rANS slot table, filled a run per symbol** (`fcdfd249`, `landed`).
  `Vec::resize` per symbol became one allocation and `fill`; VirtualCity's
  payloads decoded back to back 7.31 -> 6.95 ms in WASM, native flat.
- **One copy of a primitive's bytes into JavaScript** (`0626a314`, `landed`).
  `attributeBytes`/`indexBytes` returned a `Vec<u8>` (a copy, then the glue's
  copy) and the app wrapped each in `new Uint8Array` (a third). 3-5% on all
  five models.
- **Draft UID validation without formatting** (`4c57614a`, `landed`). Every
  validation formatted `kind[index]` for every object; the document checks
  fell 3.27M -> 1.64M instructions on VirtualCity.
- **The document validated once per state of it** (`0f7524da`, `landed`,
  breaking). With `strict-validation` a validation still cost ~0.36 ms in
  WASM, paid per `readPrimitives` batch and per `readPrimitive`.
  `Import::document` became private, behind a mark `document_mut` drops.
  VirtualCity in the converter build: one primitive per call 64 -> 5.6 ms,
  batches of 32 7.9 -> 5.7 ms.
- **JSON strings copied a run at a time** (`null`, `probe/json-string-runs`).
  26.99M against 26.92M instructions, open time unchanged. The parse is
  dominated by allocation -- ~62,000 `malloc`s for 490 kB, one per key, string
  and number plus every object and array growing -- ~11M of its 27M with the
  frees; the character loop was not the cost.
- **JSON arrays and objects sized exactly** (`0bbe70e1`, `landed`). Open
  containers' entries wait on two shared stacks and a closing one takes its
  own with `split_off`, one exact allocation, instead of each growing a
  vector by doubling. VirtualCity: 37,547 -> 36,008 allocations, peak heap
  4.3 -> 3.4 bytes per input byte, the parse 17.5M -> 16.5M instructions,
  WASM open 1.96 -> 1.88 ms. Few glTF objects outgrow the first allocation,
  which is why the count barely moves.
- **talc as the WASM allocator** (`rejected`, `probe/wasm-talc`). talc 5.1.1's
  `WasmDynamicTalc` read no faster than dlmalloc (VirtualCity open 1.87-2.16
  against 1.78-1.94 ms) and grew the module 143.0 -> 154.5 kB gzip.
- **rlsf and rusty_alloc as the WASM allocator** (`rejected`,
  `probe/wasm-rlsf`, `probe/wasm-rusty-alloc`). The ceiling was small before
  either was built: dlmalloc itself is 5.4% of the open profile, the `Vec`
  growth around it another 11.3%. Medians of 6: rlsf 0.2's TLSF
  `SmallGlobalTlsf` opened VirtualCity in 2.18 ms and BrainStem in 1.04
  against dlmalloc's 1.84 and 0.94, though it shrank the module 143.1 ->
  134.9 kB gzip; rusty_alloc-api 2.2.5, a pure-Rust mimalloc design, opened
  in 2.02 and 1.03 and grew it to 150.3 kB. Reads and copies stayed within
  noise for both. The rest of the crates.io allocator list is bump arenas
  that never free, single-threaded free lists slower than dlmalloc
  (`linked_list_allocator`, `lol_alloc`) or the unmaintained `wee_alloc`.
- **mimalloc** (`diagnostic`, not built). `libmimalloc-sys` 0.1.49 compiles
  mimalloc's C with system layers for Windows, macOS, Unix, WASI and
  Emscripten, none for `wasm32-unknown-unknown`; it would need clang with a
  WASM target, libc headers and a `memory.grow` layer of our own.

After them, against upstream (11 rounds, a loaded machine, ratios only):
`bun_zipper.glb` 0.66, Corset 0.85, CesiumMilkTruck 0.87, Lantern 0.93,
BrainStem 0.94, BoomBox 0.95, VirtualCity 1.17 -- the last now opening its
490 kB of JSON in ~1.9 ms against `JSON.parse`'s ~1.0, decoding small Draco
streams ~10% slower per stream, and copying out. Size is upstream's: 149.5
kB gzip for gltf-wasm and its glue against 91.8 kB for the decoder, its glue
and both three.js loaders.

### glTF JSON As A Flat Tape

2026-10-09. The round above left VirtualCity opening in ~1.9 ms against
`JSON.parse`'s ~1.0, and its open profile said where: building the `Value`
tree was 59% of open and free together, dropping it another 20%. Each key,
string, number and container was a heap block of its own, and no allocator
swap could reach that. The fix was the one an outside survey ranked first: a
flat tape.

- **The ceiling, measured on a prototype before the API was touched.** A
  scratch crate at gltf-wasm's profile parsed VirtualCity's 493 kB of JSON
  into one vector of 12-byte nodes, with strings and numbers left as spans of
  the input, which is checked as UTF-8 once up front. Medians of 41 in WASM:
  `JSON.parse` 0.87 ms, the tree parsed and dropped 1.88, the tape 0.63.
  Native: 2.3-3.8 ms against 0.35-0.37.
- **The shape that shipped.** `Document` holds a tape or a tree, whichever it
  was last given. Parsing builds only the tape. `as_value_mut` builds the tree
  and drops the tape, and the next read lays the tree out as a tape again.
  `as_value` builds the tree on demand and keeps it. Every read, the views
  included, goes through `JsonRef`, a `Copy` position in the tape. An array's
  items sit contiguously in a slot table, so `accessors[i]` takes one step.
  `JsonValue::parse` became the tape parser plus a copy out, and the old
  parser is gone. Breaking: the views return `JsonRef` where they returned
  `&JsonValue`.
- **WASM open** (`gltfsplit2.mjs`, medians of 30, 3 rounds): VirtualCity
  1.78-1.87 -> 1.20-1.21 ms against `JSON.parse`'s 0.87-1.0. BrainStem
  0.93-0.98 -> 0.71-0.75.
- **Reads paid for it at first.** `readPrimitives` on VirtualCity went up by
  ~0.5 ms. The JSON accesses in the read profile came to ~11% against the
  tree's ~3%, and `JsonRef::as_str` was 3.6% of that on its own: a lookup took
  each key as a `&str`, and slicing a `str` checks character boundaries at
  both ends. Lookups now compare key bytes, and `as_u64` reads digits
  directly, which brings the JSON accesses back to ~3.5% and reads back
  within noise of the tree's.
- **Native validation is slower, and was bisected down.** Instructions for
  one draft-profile document validation of VirtualCity under callgrind:
  1.64M on the tree, 4.33M on the first tape. Comparing a key's length before
  its bytes brought that to 3.13M. Giving each key node the index of the next
  member (16-byte nodes), so a lookup never reads the values it passes over,
  brought it to 2.69M. Counting the root arrays once instead of finding one on
  every reference, and hoisting `extensionsUsed` and `accessors` out of the
  Draco loop, brought it to 2.29M. Comparing keys with an inline byte loop
  instead of `memcmp` was `null` (2.31M) and was reverted. Extension
  validation is at 0.93M against 0.79M. The rest is the tape's cost per
  lookup, with each member step reading a node rather than walking a slice.
  Parsing and validating together are still 3.5x faster natively:
  `Document::from_json_bytes` went from 2.28-2.47 ms to 0.42-0.46 ms on
  Windows' system allocator.
- **Against upstream** (`gltfbench.mjs`, 11 rounds, ratios of medians):
  VirtualCity 1.21 -> 1.07, BrainStem 0.94 -> 0.91. Corset (0.84), Lantern
  (0.90-0.93), BoomBox (0.93-0.94), CesiumMilkTruck (0.93-0.97) and
  `bun_zipper.glb` (0.65-0.66) are unchanged within noise. Every attribute and
  index matched upstream's.
- **Size grew.** The release module went 358,791 -> 367,095 bytes, 143.2 ->
  146.9 kB gzip, and the converter build 281.6 -> 287.2 kB. The tree is still
  how a document is edited, so both forms ship along with the conversion
  between them. Reads through `JsonRef` also compile to more code than slice
  iteration. Serializing only through the tape took back 0.25 kB.

### Lazy Subtrees, Priced Before Built

2026-10-09. The next step after the tape was to leave subtrees nobody reads
unbuilt, scanned for validity only. Opening and reading VirtualCity touches
`accessors`, `bufferViews`, `meshes` and `buffers`. The rest is `nodes`,
`materials`, `animations`, `cameras`, `textures` and `images`, which is 37% of
its minified JSON (24% of BrainStem's). Before building that, the ceiling was
measured on a scratch crate that compiles the shipped `tape.rs` in place
beside a scanner checking the same grammar and recording nothing
(`probe/json-tape-skim`).

- **Lazy subtrees** (`rejected`, not built). In WASM at gltf-wasm's profile,
  medians of 41 on VirtualCity: the tape 0.63 ms, the scan alone 0.51-0.54.
  Building nodes is ~20% of the parse and the scan is the rest, so skipping
  nodes for 37% of the text saves ~0.05 ms of a 1.2 ms open. The converter
  reads `nodes` and `materials` anyway, so it would scan them twice.
- **SWAR scanning** (`null`, `probe/json-tape-skim`). Skipping whitespace runs
  and string bodies eight bytes at a time made the scan slower, 0.67-0.70 ms
  against 0.51-0.54. glTF's indentation runs and keys are a few bytes long,
  shorter than a word costs to load and test at `opt-level = "z"`.
- **The optimization level was the lever** (`landed`, `3cf02cd9`). The same
  tape parse at `opt-level` z / s / 2 / 3: 0.63 / 0.44 / 0.42 / 0.42 ms. At
  `z` the per-byte steps stay calls. `#[inline(always)]` on `space`, `take`,
  `digits` and `Tape::push` recovers most of it while the crate stays at `z`
  (0.46-0.48 ms on the scratch crate). The same on `string`, `key` and
  `number` added nothing. In gltf-wasm (`gltfsplit2.mjs`, 3 rounds,
  alternating order) VirtualCity opens in 1.09-1.11 ms instead of 1.19-1.23,
  and BrainStem in 0.65-0.68 instead of 0.69-0.73. The module grows by 235
  bytes of gzip. Raising the whole crate to `s` was not taken: the hot path
  is these four functions, and the rest of the crate is written for size.

### The Tape's Size, Taken Back

2026-10-09. The tape left gltf-wasm's release module at 147.2 kB gzip, 4.0
over the tree's 143.2, and the converter build at 287.4 against 281.6.
`twiggy` on builds that keep their names (`CARGO_PROFILE_RELEASE_STRIP=false`
and `wasm-bindgen --keep-debug`, compared with the crate hashes stripped from
the names) said where it went.

- **The tree was still in the reader.** It was there for two callers.
  `Import::to_bytes` to a GLB cloned the document, edited it as a tree and
  serialized it. `DracoExtension::remap_binary_references`, which no reader
  calls, was kept alive by the handler table. The GLB's JSON is now written
  from the tape with patches, each one replacing a value or appending members
  to an object, and a test holds it to the tree edit byte for byte. The
  handler opts into binary transforms only with `write`. That dropped
  `as_value_mut`, the tree copy and the second serializer from the reader.
- **A sort nobody needed** (3.7 kB of code). Packing a Draco primitive
  collected the accessors' `normalized` flags into a `BTreeMap<String, bool>`,
  and building a map from an iterator sorts it. The flags now come from a
  lookup into the contract, which already holds them per semantic.
- **What the first cut added to the converter.** Sorting the patches brought
  a 3 kB unstable sort, and `from_draco_mesh` taking `impl Fn` compiled
  twice. Patches are now inserted in order, being few and nearly sorted, the
  lookup is a `&dyn Fn`, and the encoder's own two maps became `Vec`s.

Release module 147.2 -> 142.4 kB gzip, 0.8 under the tree's. Converter 287.4
-> 284.6 kB, 3.0 over it. What the reader still carries for edits is the tree
laid out as a tape inside `Document::as_json` (~0.8 kB raw) and the tree's
drop (~0.6 kB). Removing those would take an indirect call in place of a
direct one. VirtualCity's open and read times are unchanged within noise.

### The glTF Reader Against Upstream's, By Size

2026-10-09. After the tape, gltf-wasm's release module read every sample
model as fast as upstream's glTF decoder driven by three.js or faster, and was
1.63x its size: 150.5 kB gzip with its glue against 92.1 kB for
`draco_decoder_gltf.wasm`, its glue and the two loaders (node's zlib at level
9, which reads ~0.5 kB above the build tool's figure). The brief was size
without speed. The module was read with names kept through wasm-opt (wasm-opt
117 crashes on DWARF, so `wasm-bindgen` without `--keep-debug`, then
`wasm-opt -g`). `DracoExtension::decode_primitive` is 100 kB with the whole
decoder inlined into it, of 356 kB, and the data segments are 40 kB, ~30 kB of
it error messages.

- **Point clouds** (`landed`, `19e2a0d3`, `86ef0f3d`). Upstream's
  `DRACO_GLTF_BITSTREAM` build enables mesh compression, normal encoding and
  the standard edgebreaker, and no point clouds, because
  `KHR_draco_mesh_compression` allows only `TRIANGLES` and `TRIANGLE_STRIP`.
  Our `draco-decode` pulled in `point_cloud_decode`, on purpose since 0.6.0,
  for files that put a point cloud under the extension anyway. It is now a
  feature of its own, in `full` and in the converter build, and out of the
  release module: 142.4 -> 126.5 kB. The valence edgebreaker stays, and
  upstream keeps it too: the traversal its glTF build drops is the old
  predictive one, which this port does not have.
- **The topology-split map** (`landed`, `bebf0fcd`). The edgebreaker
  connectivity decoder kept split corners in a `HashMap<i32, CornerIndex>`,
  which brought SipHash and `RandomState` into a decoder whose keys run below
  the symbol count. Indexed instead: -1.27 kB. `decode_all_drc_files` fails
  when the stored corner is dropped, so the splits are covered.
- **Build paths** (`landed`, `84b308fe`). 56 panic locations named their files
  by absolute path, the toolchain's under the builder's home directory and the repository's own,
  4.5 kB raw. With `--remap-path-prefix` from the build tool they read
  `/rustc/<commit>/...`, `/cargo/...` and `./crates/...`: only 0.13 kB of gzip,
  since gzip had already folded the repeated prefixes, but the modules no
  longer carry the builder's user name or vary with its directory layout.
- **Considered, not taken.** Error messages are the largest data and stay.
  `draco-core` at `opt-level = 2` is the rest of the gap and is the 1.7x the
  WASM decode was bought with. `rlsf` would save 8 kB and costs 10-18% of
  open (see the allocator round).

Against upstream now (`gltfbench.mjs`, 11 rounds, ratios of medians, output
identical on all seven): `bun_zipper.glb` 0.67, Corset 0.83, BrainStem 0.91,
CesiumMilkTruck 0.93, BoomBox 0.94, Lantern 0.94, VirtualCity 1.03, each
within noise of the build before these changes. Size with glue: 132.6 kB gzip
against 92.1, 1.44x (brotli 110.3 against 73.9). Every other module shrank a
little from the remapped paths, `drc-wasm` the most at 0.5 kB.

### Writing glTF JSON After An Edit

2026-10-10. Reading moved to the tape; writing had not been measured since.
Native, VirtualCity's 490 kB of JSON, 260 kB written, medians of 41:

| path | before | after |
|---|---:|---:|
| untouched document (`to_json_bytes`, the source bytes) | 0.01 ms | 0.01 ms |
| parsed document written from its tape | 0.15 ms | 0.15 ms |
| tree written directly (`JsonValue::to_vec`) | 0.34 ms | **0.17 ms** |
| tree laid out as a tape, then written | ~0.85 ms | 0.43 + 0.16 ms |

- **The regression was mine.** "The Tape's Size, Taken Back" routed an edited
  document's write through the tape to drop the tree writer (0.25 kB of
  gzip): a layout of ~0.43 ms, then a write of 0.42 ms, because every string
  laid out from a tree was marked as needing escapes and written a character
  at a time. An edited document wrote 2.5x slower than before the tape.
- **`write_string` copies runs** between the bytes that need an escape, which
  are all ASCII and so never split a UTF-8 sequence: the tree writer 0.34 ->
  0.17 ms. A test writes every control character and checks the `\u00xx`
  spelling, and fails with upper-case hex.
- **Strings laid out from a tree with nothing to escape are `Raw`**, written by
  copying: a laid-out tape writes in 0.16 ms rather than 0.42.
- **An edited document is written from its tree again**, without the layout.
  gltf-wasm: release 124.6 -> 124.9 kB gzip, converter 283.0 kB.

### draco-core's Optimization Level, Re-Measured On glTF Reads

2026-10-10. `web/Cargo.toml` raises `draco-core` to `opt-level = 2` on
`drc-wasm` figures (1.7x against `z`). Whether that holds for gltf-wasm, and
what each alternative costs, was measured rather than assumed: every level
built through the build tool, wasm-opt run by hand with the build tool's own
flags, sizes by node's zlib at level 9, speed by `gltfbench.mjs` (9 rounds,
seven models, against upstream and against the shipping build in one process).

| draco-core | wasm-opt | gzip | scene read against `2` + `-Oz` |
|---|---|---:|---|
| `z` | `-Oz` | 115.7 kB | 1.22-1.31x slower than upstream on every model, ~+40% |
| `s` | `-Oz` | **112.6 kB** | +7-16% (bun_zipper +16%, VirtualCity +12%, Corset +9%) |
| `1` | `-Oz` | 132.7 kB | +3-7%, and larger |
| **`2`** | `-Oz` | 125.9 kB | shipping |
| `2` | `-Os` | 126.0 kB | -- |
| `2` | `-O3` | 125.8 kB | within noise |
| `3` | `-Oz` | 127.4 kB | within noise, larger |

`s` is smaller than `z` here as well as faster, so `z` is never the choice
for this crate.

- **`s` with the hot spots inlined** (`rejected`, `probe/core-opt-s-hints`).
  The per-function profiles of `s` and `2` differ in a handful of small
  functions (`rabs_desc_read`, `try_push_face`, `set_left_most_corner`,
  `CornerPositions::get_by_vertex`, the portable UV predictor's
  `get_position_for_entry_id`), much of it attribution, since `2` inlines them
  into their callers. `#[inline]` on all five at `s`: 112.2 kB, and reads
  still 6-18% slower. The loss is spread over the decoder.
- **`2` with LLVM's inliner held back** (`-Cllvm-args=-inline-threshold=N`,
  which reaches every crate). 100: -1.4 kB, reads within noise. 50: -7.4 kB
  and 3-8% slower. 25 and 0 are no smaller than 50. Not taken: a global LLVM
  flag for 1.4 kB.
- **No loop unrolling** (`-unroll-threshold=0`): -0.05 kB. Unrolling is not
  where the size is.

So `opt-level = 2` stays, and on these reads it buys 7-18% over `s` (the
1.7x is against `z`, measured on `drc-wasm`'s bare decode), for 13.3 kB.
- **SIMD128** (`-Ctarget-feature=+simd128`, wasm-opt `--enable-simd`; the
  modules then hold `v128` code and fail to instantiate without it, 96.5% of
  users by caniuse in September 2026, Baseline since March 2023). At `2`:
  123.5 kB, -2.3 kB, reads within noise of the scalar build on every model;
  auto-vectorization finds little in a decoder whose loops carry entropy
  state. At `s`: 111.8 kB and still 7-19% slower. Not taken: 1.8% of size for
  a module that no longer loads anywhere SIMD is missing.

- **A newer wasm-opt** (Binaryen `version_133` from its GitHub release, SHA-256
  checked, against the `version_117` wasm-pack had cached). Same flags, same
  unoptimized input, all seven modules: -0.5% gzip on each with code to
  optimize (`drc-wasm` -1.38 kB, `fbx-wasm` -1.26, `gltf-wasm` -0.61,
  `ply-wasm` -0.30, `obj-wasm` -0.10, `stl-wasm` -0.08), `ktx2-wasm` level,
  -3.7 kB in all. glTF reads within noise of 117's. Passes `-Oz` leaves out
  (`--merge-similar-functions`, `--dae-optimizing`, `--precompute-propagate`)
  change nothing after `--converge`; stripping the producers and
  target-features sections saves 55 bytes.
- **What the published modules are optimized with** (`landed`). CI,
  `pages.yml` and `release.yml` installed wasm-opt with `apt-get install
  binaryen` on `ubuntu-24.04`, which is `108-1`, while `web/wasm-sizes.md` was
  recorded with the 117 wasm-pack had cached. Measured the same way, 108 and
  117 come to the same total (948.7 kB gzip over all seven modules), so the
  published modules were the recorded size; 133 is 944.9. The workflows now
  download Binaryen 133 from its release, checksum checked, and the build
  tool refuses `--record-sizes` with any other version, so the record and the
  shipped modules come from one wasm-opt.

### The KD-Tree Encoder On One Row

2026-10-10, Windows laptop, wall clock, Rust only. The encoder kept the shape
[The KD-Tree Walk On One Row](#the-kd-tree-walk-on-one-row) took out of the
decoder: a base row and a levels row for every depth of a tree `32 * d` levels
deep, allocated whole when the encoder is built. That is `2 * (32d + 1) * d`
values, 2.3 KB at `d = 3`, 1 MB at 62, 16.6 MB at 255 and 1.1 GB at 2048. The
encoder now walks on one row and logs each split, the decoder's scheme, and the
same short cut: a node at the current depth is the second half of the split
just made and unwinds nothing. What it holds is the row's `2d` values and a log
of at most `32d` splits at 16 bytes, grown as the walk reaches them.

The output is the same. A probe encoded 22,000 generated clouds -- every speed,
`d` from 1 to 100, noise, equal points, triplicates and a lattice, 1 to 300
points -- with both builds, and every stream hashed identically. The same probe
disagreed on 8,099 of them with the unwind condition off by one. The C++ parity
tests for point clouds pass at all eleven speeds.

Best of 100 encodes of a generated cloud, median over six rounds that
alternated which build ran first:

| `d` | points | speed | before | after | |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 50,000 | 10 | `5,138 us` | `5,008 us` | `-2.5%` |
| 3 | 50,000 | 8 | `5,600 us` | `5,434 us` | `-3.0%` |
| 6 | 20,000 | 6 | `2,580 us` | `2,542 us` | `-1.5%` |
| 64 | 2,000 | 8 | `928 us` | `766 us` | `-17.4%` |
| 255 | 500 | 8 | `692 us` | `655 us` | `-5.4%` |

The low-dimension rows sit inside the spread of a single build (`4,868` to
`5,382 us` for the first), so they say "no slower", not "faster". `pointcloud_drc
encode kdtree 200000 20` (positions and colours, `d = 6`) took `746 ms`
against `799 ms`, the new build ahead in each of four alternated pairs. The
row-per-depth copies were never where the encoder's time went -- that was
`partition`, see
[The KD-Tree Encode, Counted For The First Time](#the-kd-tree-encode-counted-for-the-first-time)
-- so the gain is the memory, with the time a side effect that grows with `d`.

### draco-core 2.3.1 Against 2.3.0

2026-10-10, same laptop, at `57d8cb22`, for the release notes: what the
2.3.0..2.3.1 changes add up to, since each round above measured only its own
step. `tools/perf-suite` compares against C++ and cannot say this.

Native: one bench built twice, against the `draco-core-v2.3.0` tag and this
tree, same release profile (fat LTO, one codegen unit), six rounds alternating
which ran first, medians of 10-40 iterations each, then the median over rounds.
Every case produced the same output size and point count on both.

| case | 2.3.0 | 2.3.1 | |
| --- | ---: | ---: | ---: |
| decode `bunny_gltf.drc` (normals) | `9,904 us` | `9,292 us` | `-6.2%` |
| decode grid 257^2, normals and UVs, speed 0 | `24.7 ms` | `23.2 ms` | `-6.2%` |
| decode the same, speed 3 | `20.5 ms` | `19.0 ms` | `-7.4%` |
| encode the same, speed 0 / 3 | `55.1 / 32.3 ms` | `53.4 / 30.7 ms` | `-3.1% / -5.0%` |
| the same at speeds 5 and 7 | | | within 1-3% |
| decode `bunny_cpp_standard.drc`, `lamp_cpp_std.drc` | | | within 1% |
| KD-tree encode, `d` 3 / 6 / 64, speed 8 | | | `-4.1% / -6.3% / -10.5%` |

Point clouds otherwise stand where 2.3.0 left them. Generated clouds of 20,000
to 500,000 points, nine rounds rotating 2.3.0, this tree and this tree with
`fcdfd249` reverted: KD-tree decode within 1.1%, sequential decode within 1.5%
(`-3.1%` at `d` 64), sequential encode within 0.8%, and the revert reads the
same as the tree. A first pass on clouds ten times smaller put sequential
decode at `+13%` and `+27%`; a rerun put the same cases at `-8%` and `-4%`.
Decodes of half a millisecond are not resolvable by this method, so the
figures above are from the larger clouds.

WASM: `drc-wasm` with `read` alone, built twice from this tree's `web/`, once
against 2.3.0's `draco-core` and once against this one, both through `wasm-opt`
133 with `build-tool`'s flags, so only the core differs. Node 24.21, the
harness of [WASM Decode Against Upstream's](#wasm-decode-against-upstreams-an-i128-nobody-priced),
both arms and upstream 1.5.7-100's `draco_decoder_gltf.wasm` in one process,
nine rounds, outputs compared first:

| file | 2.3.0 | 2.3.1 | | upstream |
| --- | ---: | ---: | ---: | ---: |
| bunny_cpp (normals) | `17.1 ms` | `11.9 ms` | `-29%` | `13.9 ms` |
| bunny_gltf (normals) | `17.2 ms` | `11.8 ms` | `-31%` | `15.2 ms` |
| grid 257^2, standard | `28.3 ms` | `18.2 ms` | `-35%` | `22.8 ms` |
| grid 257^2, valence | `35.2 ms` | `25.4 ms` | `-28%` | `27.8 ms` |
| grid 257^2 with UVs, cl10 | `45.1 ms` | `32.6 ms` | `-27%` | `35.7 ms` |
| grid 257^2 with UVs, cl5 | `19.0 ms` | `18.3 ms` | `-3%` | `19.7 ms` |

The cl5 stream uses neither predictor the release changed, so it is the
control. 2.3.0 trailed upstream's module on every mesh with predicted normals;
2.3.1 is ahead on all of them. Most of it is the 128-bit arithmetic gone from
the normal predictor, which wasm32 has no instructions for.

### KTX2 In WASM: zrip, And The Transcoder's Optimization Level

2026-10-10, same laptop. A re-run of
[KTX2: Zstd, And Which Decoder](#ktx2-zstd-and-which-decoder) found the field
moved: over the four Zstd fixtures, against C zstd 1.5.6, outputs checked
first, best of seven, two runs:

| decoder | time against C | `unsafe` |
| --- | ---: | ---: |
| this crate's `ruzstd` 0.7.3 block loop | `3.02-3.17x` | ~35 |
| `ruzstd` 0.9.0 `decode_all`, and its fork `turnloop-zstd-decoder` | `3.0-3.1x` | ~39 / ~44 |
| `zrip` 0.8.11 one-shot, `paranoid` | `0.81-0.85x` | 0 |
| `zrip` 0.8.11 one-shot | `0.76-0.82x` | 37 |
| `zrip` 0.8.11 streaming | `2.1-2.7x` | 0-37 |
| `structured-zstd` 0.1.0 | `0.69-0.73x` | ~1,260 |
| `zstdx` 0.2 | `0.82-0.90x` | ~280 |
| `zstd-pure-rs` 0.2 | `0.92-0.99x` | ~510 |

`zrip`'s one-shot path now checks a frame's declared size against the
caller's limit before reserving it, and reserves at most `min(declared,
128 MiB)`. That answers half of why it was rejected: a level may still claim
anything under `layerCount`, so the declaration is taken only when it is at
most 256 times the level's compressed bytes (or 1 MiB), read from the frame
and block headers without decoding, and anything claiming more goes through
the streaming decoder, which grows on bytes it has produced. Built, with
tests for both paths and for a frame declaring 128 MiB over one RLE block,
on `probe/zrip-ktx2`. Natively the Zstd stage went from `3.2x` C's time to
`1.04x`.

`draco-texture` ships only in `ktx2-wasm`, so the browser decides. `zrip`
needs Rust 1.89 against the workspace's 1.88, and the module grows by
14.3 kB of gzip, 173.7 to 188.0. The Zstd stage alone, in a module of
nothing else, at opt-level `"z"` as the web profile builds dependencies:
`ruzstd` 2,759 us over every Zstd level, `zrip` one-shot 1,472, streaming
1,796; at opt-level 2, 2,448 / 1,276 / 1,562.

Whole decodes, `Ktx2File` then `decodeRgba` on every level of every Basis
fixture, eight builds in one Node 24.21 process, rounds rotated, each sample
about 30 ms of repeats, medians of eleven, every build's RGBA compared first.
A second copy of the current build, loaded first, measured 6-17% slower than
the same build loaded second: the first module instantiated pays something
the others do not, so it is a sacrifice and the ratios are against the
second. Against the current build (`ruzstd`, transcoder at `"z"`):

| fixture | transcoder `"s"` | 2 | 3 | `zrip` | `zrip`, transcoder 2 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `uastc_alpha_v250` (Zstd) | `0.76` | `0.42` | `0.40` | `0.98` | `0.41` |
| `sample_uastc_zstd` | `0.93` | `0.80` | `0.76` | `0.91` | `0.69` |
| `2d_uastc` (Zstd) | `0.97` | `0.90` | `0.90` | `0.99` | `0.87` |
| `sample_etc1s` | `0.99` | `0.89` | `0.83` | `0.99` | `0.88` |
| `facecap` (ETC1S) | `1.01` | `0.88` | `0.87` | `1.03` | `0.90` |
| `2d_etc1s` | `1.01` | `0.93` | `0.93` | `1.08` | `0.99` |
| `etc1s_alpha_v250` | `1.00` | `0.99` | `0.96` | `1.02` | `0.97` |
| all | `0.98` | `0.87` | `0.84` | `1.01` | `0.86` |
| gzip | `-0.7 kB` | `+8.7 kB` | `+14.4 kB` | `+14.3 kB` | `+23.9 kB` |

The ETC1S fixtures carry no Zstd, so what `zrip` moves on them, `+2%` to
`+8%`, is this harness's floor. Against it `zrip` gains on one file, and
pays for the module what raising the transcoder's level does. An earlier pass
with five repeats a sample and the current build first put `2d_uastc` at
`+16%` to `+40%` with `zrip`; this one, which removes both, puts it at
`0.99`.

Verdicts: `zrip` is `deferred` -- right natively, not yet worth its size in
the one place this crate runs; a decoder that reaches the Zstd stage's 2x
without the module cost would change that. The transcoder's level is
`landed`: at 2 it is the `draco-core` and `draco-io` case again, UASTC up to
`2.4x` and every file but one beyond the floor, for 5% of the module.
`web/Cargo.toml` carries it as a per-package override, and the recorded
`ktx2-wasm` went from 174,986 to 184,133 bytes of gzip.

### `decode_draco` Against draco3d, And The Pool

2026-10-10, same laptop, at `b51e8956`, Node 24.21. What a three.js page
would see on switching from `DRACOLoader`: the `@draco-rust/decoder` root
entry as `build-tool --npm` publishes it, against `draco3d` 1.5.7's decoder
module, which is what `DRACOLoader` loads. Both do `DRACOLoader`'s work for a
`.drc` file: position, normal, colour and texture coordinates by type, as
`Float32Array`, and the index, copied out of the module. One thread, A and B
alternating in order, 31 samples after 5 warm-ups, medians. This module is
instantiated first, which the KTX2 round above found costs the first one
6-17%, so the ratios lean toward draco3d.

| fixture | `decode_draco` | draco3d | draco3d / ours |
| --- | ---: | ---: | ---: |
| `bunny_cpp_standard.drc` (sequential) | `3.03 ms` | `5.68 ms` | `1.88x` |
| `bunny_gltf.drc` (edgebreaker) | `12.63 ms` | `20.52 ms` | `1.63x` |
| `bunny_cpp.drc` | `12.15 ms` | `15.10 ms` | `1.24x` |
| `lamp_cpp_std.drc` | `2.13 ms` | `2.10 ms` | `0.99x` |
| `car.drc` | `0.06 ms` | `0.15 ms` | `2.48x` |

`createDecoderPool`, eight `bunny_gltf.drc` decodes in flight at once,
medians of nine after a warm-up round:

| workers | 8 streams |
| ---: | ---: |
| 0 (this thread) | `98.3 ms` |
| 1 | `90.5 ms` |
| 2 | `56.6 ms` |
| 4 | `41.6 ms` |

One worker matching the calling thread says the transfers in both directions
cost nothing measurable here; four reach 2.4x, not 4x, on a laptop whose clock
drops under sustained multi-core load. `lamp_cpp_std.drc` is the one file at
parity; nothing in this round says why, and it is where a decode profile
would start.

Verdict: `diagnostic`. `DRACOLoader` itself, with its own worker pool and
`GLTFLoader` on top, was not run: `three` is not a dependency of the web
tests, and a browser comparison through it is the measurement still owed.

### `createDracoLoader` Against DRACOLoader, In The Browser

2026-10-10, same laptop, at `c443d97f` with `@draco-rust/decoder` rebuilt by
`build-tool --npm`. The comparison the round above left owed, now that `three`
0.186.1 is a dev dependency: `web/scripts/bench-three-draco-loader.mjs` runs
the `mesh` entry's `createDracoLoader(THREE)` and three's own `DRACOLoader`,
which loads upstream's Draco 1.5.7 decoder, in headless Chromium through
Playwright, both limited to four workers. Every sample is a fresh page that
loads its own module, the arms alternate in order, and one sacrificial page
of each goes first. Medians of two full runs:

| scenario | ours | DRACOLoader | DRACOLoader / ours |
| --- | ---: | ---: | ---: |
| cold: a new loader to the first `bun_zipper.glb` (n=11) | `71.2 / 63.0 ms` | `73.6 / 69.3 ms` | `1.03 / 1.10x` |
| `bun_zipper.glb` through `GLTFLoader`, warm (n=36) | `20.8 / 19.7 ms` | `32.3 / 32.3 ms` | `1.55 / 1.64x` |
| 16 `bunny_gltf.drc` at once, edgebreaker (n=28) | `77.1 / 76.1 ms` | `103.8 / 100.9 ms` | `1.35 / 1.33x` |
| 16 `bunny_cpp_standard.drc` at once, sequential (n=28) | `14.7 / 14.0 ms` | `28.3 / 28.1 ms` | `1.93 / 2.01x` |

The control, this loader against a second copy of itself, read `1.01x`,
`1.01x`, `1.03x` and `0.97x` on the four rows: the floor is about 3%, so every
warm row is real and the cold one is at most a small win. Cold is mostly
compiling the module and starting a worker, which both sides pay alike from
a local disk; over a network the download decides it instead. Gzip, as a page
downloads it:

| | wasm | JavaScript | total |
| --- | ---: | ---: | ---: |
| `@draco-rust/decoder/mesh` with `pool`, `worker` and `three` | `78.8 kB` | `9.6 kB` | `88.4 kB` |
| `DRACOLoader`'s default decoder (`libs/draco/`) | `88.2 kB` | `11.7 kB` | `99.9 kB` |
| `DRACOLoader`'s glTF-only decoder (`libs/draco/gltf/`) | `63.2 kB` | `11.5 kB` | `74.8 kB` |

The glTF-only decoder is the one a size-conscious page would pick, and
against it this entry is `13.6 kB` larger. That is where the next size round
starts: what `mesh` carries that a glTF Draco stream cannot use.

Verdict: `diagnostic`. The warm ratios sit near the single-thread ones in the
round above, so the pool passes the decoder's speed through without eating
it.

### Draco 1.5.7 vs 1.5.9 On The Same Rust Commit

2026-11-24, `180b9de7`, AMD Ryzen AI 7 350 with Radeon 860M, Windows, 16
threads, rustc 1.100.0, MSVC 19.44.35223.0. The same Rust tree was measured
against both stock C++ tags, each built x64 Release with the same Visual Studio
generator and compiler. The source refs were `1.5.7`
(`8786740086a9f4d83f44aa83badfbea4dce7a1b5`) and `1.5.9`
(`554628821c3448319d7d4ae48db170b8c63e1aaf`). Five uncommitted documentation
and npm-pin edits were present; no Rust source was modified. The perf-suite used
`--allow-dirty` and recorded that state in each report.

Both full suites completed with 950 rows each. The 1.5.7 and 1.5.9 runs each
repeated the seeded sweep three times (264 rows per sweep), and every compared
output matched. KTX2 also completed; Zstd was skipped because no
`ZSTD_SOURCE_DIR` was supplied.

Seeded sweep speedup (`C++ time / Rust time`), across the 12 position-only
meshes and all four families:

| Speed | Encode 1.5.7 | Encode 1.5.9 | Decode 1.5.7 | Decode 1.5.9 |
| ---: | ---: | ---: | ---: | ---: |
| 0 | `1.64x` | `1.67x` | `1.36x` | `1.38x` |
| 1 | `1.74x` | `1.73x` | `1.43x` | `1.43x` |
| 2 | `1.97x` | `1.94x` | `1.52x` | `1.72x` |
| 3 | `1.99x` | `1.92x` | `1.40x` | `1.48x` |
| 4 | `1.96x` | `2.02x` | `1.38x` | `1.54x` |
| 5 | `2.05x` | `2.07x` | `1.32x` | `1.35x` |
| 6 | `2.01x` | `2.11x` | `1.33x` | `1.36x` |
| 7 | `2.07x` | `2.07x` | `1.34x` | `1.30x` |
| 8 | `2.17x` | `2.15x` | `1.44x` | `1.46x` |
| 9 | `2.14x` | `2.13x` | `1.40x` | `1.46x` |
| 10 | `3.02x` | `3.14x` | `2.13x` | `2.02x` |

Per-family ranges across the 11 speeds, computed with the same per-run median
over meshes and then median over the three runs:

| Family | Encode 1.5.7 | Encode 1.5.9 | Decode 1.5.7 | Decode 1.5.9 |
| --- | ---: | ---: | ---: | ---: |
| fan | `3.12–21.86x` | `3.24–23.86x` | `1.32–2.12x` | `1.31–2.29x` |
| grid | `1.61–2.82x` | `1.59–3.24x` | `1.25–1.82x` | `1.18–2.01x` |
| ribbon | `1.46–3.16x` | `1.53–2.60x` | `0.99–2.54x` | `1.43–1.98x` |
| torus | `1.64–2.77x` | `1.66–2.83x` | `1.08–2.07x` | `1.22–1.99x` |

On Draco 1.5.9, all 88 family/operation/speed cells favor Rust; the slowest
ratio is `1.18x` on grid decode. Against 1.5.7, ribbon decode had one
near-parity cell at `0.99x`. The aggregate ratios move modestly by mode; there
is no broad performance reversal on the new baseline. The family table also
resolves the previous snapshot's blind spot: the overall median could hide a
family that was behind, while the 1.5.9 ranges show each family separately.

The 1.5.9 compatibility rerun passed the six C++-tool test targets from CI
(18 tests), the complete `draco-cpp-test-bridge` suite (55 passed; the external
corpus probe was ignored because `DRACO_CORPUS_DIR` was not set; one doctest is
also marked ignored), and the npm interop check on `draco3d@1.5.9` (661
attribute arrays, 67 indices and 228 matching refusals). `test:gltf-draco-write`
passed as well. No code change was made from these measurements.

## Unexplored

Leads this document has evidence for and has not followed, roughly by size of
what is known to be behind them. Each says what was measured, what was not,
and the smallest next step -- a fresh session should be able to start from any
one line.

### What the point-cloud round left behind

- **A differenced column is three passes where one written as it is is
  none** ([Three Shorter Sums, All Null](#three-shorter-sums-all-null)): the
  zigzag from symbols to corrections, the check, the sum -- about 0.57 ms on
  1.9M values, and most of what a searched splat still loses to the spatial
  order on decode (24 of 28 ms on the 1.9M one). The add is not the cost, so
  the next step is fewer passes: the zigzag folded into the sum, which means
  handing the transform symbols rather than corrections. A lidar's searched
  stream loses its 4% elsewhere -- its colours move from tagged to raw rANS,
  paired with a shorter attribute, leaving 21M of their 32M symbols on one
  chain the format does not split. A span that is not a power of two still
  takes the general step.
- **The PLY reader still matches property names as strings** for every
  property of every vertex. It no longer shows in the profile after the
  allocations went, but a per-property action table built once would remove
  it outright.

### What the KTX2 rounds left behind

- **UASTC on a texture that is not mostly solid.** The fixtures' UASTC blocks
  are 88% solid-colour, so the `0.87x` against the reference is weighted
  toward the solid path. The full unpack was sped up too, but never measured
  on its own; a busy UASTC texture is the fixture that would say how it
  stands.
- **The fuzz corpus on CI is heavier than any local copy.** `ktx2_transcode`
  ran at 12 executions a second there before the converter tables were
  shared; the next soaks say what it runs at now.

### What the fan round left behind

The fan's `O(valence^2)` stage is fixed; what it touched on the way is not.

- **C++ still pays `16,968` us for the fan table against Rust's `886`.** That
  is upstream's cost, not the port's, and it means every fan-family ratio in
  this document is now measuring how slow the reference is on this topology
  rather than how fast the port is. A comparison that says something about the
  port needs a payload where both sides are linear.
- **The second-slot fallback in the sink index is unexercised.** A thousand
  random soups never produced a walk where the first matching entry is the one
  that closes the 1-ring and a later one is the real non-manifold edge.
  Either a construction for it exists and should become a test, or the case is
  unreachable and the code can say so -- neither has been established.
- **Whether the sweep count can be forced past three.** Bounded above by the
  number of breaks, observed at three across every soup tried, and the gap
  between those two is the whole question of whether the restart is ever worth
  code. A mesh that forces a fourth sweep would settle it; none was found.
- **`compute_opposite_corners` and `compute_vertex_corners` are now the whole
  of `init`,** at roughly `800` and `210` us on a 18k-face mesh, and neither
  has been split further. The table is `45%` of a position-only encode, so
  they are the next-largest known block in the encoder.

### Not yet split, though the tools now exist

- **The seeded families at speeds other than 5.** Speed 5 is the only one
  decomposed per family. Speeds 0-1 run constrained multi-parallelogram over
  the valence traversal and speeds 8-10 run difference prediction over single
  connectivity -- different code, and the per-family ratios there are
  unknown. `dump_seeded_meshes_as_obj` plus `encode_loop` covers it in one
  pass.
- **`6-10%` of decode is unexplained**, and the profile says it is spread
  across the real decoders rather than pooled anywhere: connectivity `14.6%`,
  raw symbols `10.0%`, traversal `5.1%`, parallelogram prediction `5.3%`.
  Nothing in that list does work C++ does not -- the load counts already said
  so. The one bucket that is not decode work is memory management at `~15%`,
  which is where an attack should go.
- ~~The `~100` us of unattributed attribute-phase setup~~ -- split and largely
  spent; see "The Setup Nobody Had Split, Split" above. What remains of the
  mapping fix is the corner walk itself, which upstream's
  `UpdatePointToAttributeIndexMapping` also pays.
- ~~The unidentified large decode buffers~~ -- all named in the same section;
  the doubling overshoot among them is fixed (`68eb30b`). What remains is
  `~2.1` MB across `~52` allocations for a `330` KB mesh, now all accounted
  for as either upstream-equivalent work buffers or the four legitimate
  value-pipeline buffers.
- ~~The separate `values` buffer~~ -- folded into the corrections in
  `bbbe34e`; see "In-Place Prediction" above.
- ~~Per-site byte totals for the ribbon surplus~~ -- taken; see "The dhat
  Round" above. Surplus now `~0.6` MB: one connectivity-decoder
  reallocation and the B5 traversal vectors are what remains named.
- **The mimalloc matrix must not be the only decode reading.** The same two
  copy removals read `0-2%` under mimalloc and `3-4.6%` under System -- the
  allocator swap masks exactly the cost the memory rounds are removing.
  Take decode clocks under System (accepting its spread), and treat the
  allocation counters as the primary metric for memory changes.
- **The encoder's two remaining table-build stages.** The `#[inline(never)]`
  probe split `encode_geometry_data`; of the four stages it named,
  `compute_opposite_corners` and `find_holes` are now at parity or better, and
  two are not: `break_non_manifold_edges` `1.19x` and `compute_vertex_corners`
  `1.39x`, together `+2.2M` on `43.7M`. On the encode an instruction is a
  microsecond, so this is the best-paying target left anywhere. What is
  underneath, per file: `slice/index.rs` `1.58M` in `break_non_manifold_edges`
  alone, `671K` in `compute_vertex_corners`, and `next_in_face`/`prev_in_face`
  at `1.1M` across the two -- which the "not a target" entry below covers, so
  the checks are the part worth attacking. Neither stage shows a `raw_vec` or
  `ptr::non_null` row worth naming, so the `Vec`-pointer-reload story the
  decode's growth rows tell does not apply here and a split-borrow refactor
  would buy nothing. Re-apply the probe to split them further; it is five
  lines and reverts clean.
  `compute_vertex_corners` reads each face's three vertices twice -- once
  through `is_degenerated` and once in its per-corner loop -- and the second
  read can be dropped, because any corner whose map entry an earlier walk
  rewrote was also marked visited and is skipped before the read. Analysed,
  worth about `200K`, not taken.
- **An encode-side call-count comparison against C++.** Instrumenting every
  `CornerTable` method and comparing exact counts is what produced decode's
  rounds two and three -- the two largest decode wins of the campaign. It has
  never been run on the encoder. The stage split above is the coarse version
  of it; the per-method counts are still unrun.
- **The connectivity excesses still standing.** Of the four "Callgrind, Both
  Sides" left, two are closed -- `decode_raw_symbols` and the corner table's
  per-face growth -- and two are not: the symbol loop itself (`3.19M` against
  `2.25M`) and `mark_vert_not_hole` (`292K`, and C++ pays `526K` in
  `stl_bvector.h` for the same table, so this one is the port ahead rather than
  behind). Connectivity as a group is still the whole of the decode gap. Read
  the conversion caution first, which is now measured rather than estimated:
  see "What The Clock Said About All Of It" -- a decode change that only moves
  off-chain work moved the clock by nothing.
- **The corner table's per-face append, which is growth rather than bytes.**
  `try_push_face` extends two vectors by three sentinels a face, and
  `corner_to_vertex_map`'s three are always overwritten -- every symbol arm
  writes all three corners of its new face. `opposite_corners`' three are not.
  Appending the real vertices instead would drop one `extend_from_slice` and
  three bounds-checked writes a face, about `160K` on the grid; the cost is
  that the two tables would be deliberately out of step between the push and
  the arm, and `try_push_face`'s fast path is guarded on exactly that
  invariant. Analysed, not taken. The pre-sizing alternative -- resize both
  tables to the already-reserved bound once -- was rejected for a different
  reason: it trades real instructions for a `rep`-string fill, which is a win
  in time and a loss in the count, and it makes an input-capped *reservation*
  resident where today it is only mapped.

### Known shapes, unmeasured

- ~~**`build_encoded_mesh_info` is `4-5%` of an encode**~~ -- settled. It was
  `1.8-2.6%` by the time it was removed, the two rounds above having taken the
  duplicate `compute_parameters` out of it first, and it is now built on demand
  rather than on every encode.
- **What is left of speed 0's allocations.** The exclusion mask is gone, but
  speed 0 still allocates `177-312` times per encode against `74-89` at speeds
  5-8. Smaller than what was just removed and no longer one size repeated, so
  the histogram will not answer it as cleanly; the remaining sizes are `32`,
  `16` and `36,864` bytes, at 21, 18 and 16 allocations each on the grid.
- ~~**The kd-tree encoder still carries the six-copies-per-node pattern**~~ --
  measured, and the prediction was wrong. `pointcloud_drc` exists on both sides
  now; those rows cost under `2M` of `102M`, and the encode's cost was
  `partition`. See "The KD-Tree Encode, Counted For The First Time". The
  `dimension == 3` specialization of `partition`/`swap_points` (plus a fused
  single-pass axis scan in `get_and_encode_axis`) has now landed — see
  [KD-Tree Encode: Fused Axis Scan And `dim == 3` Partition](#kd-tree-encode-fused-axis-scan-and-dim--3-partition).
- **The three parallel `Vec`s in
  `generate_point_ids_and_corners_dfs_for_table`.** Audited in round four and
  left deliberately; demoted further by the allocator round's decisive fact.
  Folding them cuts three allocations to one and moves not a single byte --
  the data is the same size either way -- and "fewer allocations" is the
  direction the C++ counter comparison closed (the port already allocates
  fewer times than C++; the open cost is bytes). Two of the three are also
  different index spaces (`vertex_to_data_map` is per-vertex, the others
  per-entry), so the fold is smaller than the catalogue entry assumed. Do
  not spend the refactor without a measurement naming these allocations.
- **A third of the decode's data reads are `Vec` headers and bounds-check
  lengths.** Per decode of the seeded grid at speed 5, on the matched debug
  pair: `raw_vec/mod.rs` `353,508` reads, `slice/index.rs` `308,952`,
  `vec/mod.rs` `272,203` -- against a reference reaching the same tables
  through `stl_vector.h`. The concentration is `reconstruct_mesh`, at `965,033`
  reads against `DecodeConnectivity`'s `517,473`, and the cause is that every
  corner-table accessor reloads the map's data pointer and length from
  `self.corner_table` because the loop writes through the table in between.
  The read-only walks -- the traversals and the predictors -- could hold the
  two maps as local slices for their duration and are already ahead of the
  reference, so the win is in the mutating loop, where a local slice cannot be
  held. The shape that would work there is `mem::take`-ing the maps out of
  `self` for the loop and passing them as slices to free functions, which is a
  rewrite of a 350-line loop; price it against the fact that the last two
  structural rounds on this loop both measured to nothing on the clock.

### Decisions, not measurements

- ~~**`build_encoded_mesh_info` runs on every encode.**~~ Decided: it is
  derived on demand. `encoded_mesh_info()` takes `&mut self` and returns a
  `Result`, and the encode no longer fails when the *description* of it cannot
  be built. The cost of the `&mut` is that a getter now needs exclusive access;
  the alternative that keeps `&self` is a `OnceLock` plus making the build
  borrow immutably, which the active-connectivity caches it writes would have
  to give up first.
- **The allocator comparison is still one-sided, but the question is
  smaller.** `decode_matrix --features mimalloc` now measures the swap against
  the pinned reference in one process, with a control column: it is worth
  `4.3-7.1%` and most of the variance. What is still unrun is the C++ side
  swapping too, which would say whether the reference's own allocator is
  better than the platform's -- interesting, but no longer load-bearing for
  any decision here.

### A Faceless Mesh Encodes To Nothing

2026-10-31, the audit round's machine (Ryzen AI 7 350, 16 threads), one
thread, the converter's own defaults, positions at 14 bits and every generic
at 12. The converter's `.drc` export took a point cloud through the mesh
coder: `exportToDrc` passed no `point_cloud` flag, so a cloud went to the
wasm's `MeshEncoder` as a faceless mesh, and the mesh coder writes faces --
with none of the points they would have carried. The same file, the same
options, through the point-cloud coder:

| cloud | faceless mesh | point cloud, kd-tree | point cloud, sequential | sequential + order search |
| --- | ---: | ---: | ---: | ---: |
| urban scan, 10.65M points, RGB + intensity | **85 bytes** | 35.4 MB (26.6 bits/pt) | 41.2 MB (30.9) | 32.6 MB (24.5) |
| synthetic aerial, 1M | 85 | 3.35 MB (26.8) | 6.91 MB (55.3) | 1.71 MB (13.7) |
| synthetic spinning frame, 1M, shuffled | 61 | 1.49 MB (11.9) | 4.88 MB (39.1) | 1.48 MB (11.9) |
| synthetic terrestrial, 1M, shuffled | 85 | 6.46 MB (51.7) | 8.04 MB (64.3) | 3.85 MB (30.8) |
| synthetic splat, 1M, shuffled | 86 | 5.31 MB (42.5) | 5.18 MB (41.5) | 2.88 MB (23.0) |
| scan-line lidar frame, 17,238 points | 61 | 38.6 KB (17.9) | 40.2 KB (18.7) | 38.2 KB (17.7) |

The 85-byte stream is a header and an empty attribute list: decoded, it is a
mesh with no points at all, so a cloud round-tripped through the converter
came back empty. The fix routes clouds through the point-cloud coder, the
route the splat branch already took, sequential with the order search -- the
smaller of the two coders on every capture measured above and the faster
decode on all of them (0.41 s against 0.69 s on the urban scan), for roughly
twice the encode time. The order search kept a scan-ordered frame's own order
where the unconditional curve option grew that frame by 3.3%, which is why
the export asks for the search rather than the curve. Landed in the web
converter and as the encoder's `point_order_search` option; the CHANGELOG
carries the user-facing half.

### The Point-Cloud Heuristics, Re-Verified

2026-10-31, same machine, one thread. The audit's questions and what the
measurements answered.

**The order search's choice of order.** A trial-encode choice of order
("pick") had been proposed -- the estimate that picks between the input order
and the curve was measured missing the better order by `0.3-0.8%` on uniform,
splat and far-away clouds. Every miss pre-dates the trial refinement landing.
On the tree as it stands, the search returns the oracle order -- the cheapest
of input, curve and refined -- on all nine clouds tried: the five synthetics
above plus far-away, skewed, the urban scan and the scan-line frame. The
refined order wins where it can (the urban scan takes the curve's 37.6 MB
down to 32.6 MB), the estimate keeps the input order where the curve is
worse. Null result: nothing to change.

**The rANS bucket rule.** The rule -- buckets past 512 KiB of slot table, or
from two thirds of the slots owned -- was re-checked on a Zen 5 consumer part
(one of the seven the rule was measured on), by decoding a 10.65M-point scan
with the rule as written, with buckets forced off, and with the outputs
compared. The bucket path and the slot-table path read back identical
symbols. At 17 bits of position precision, where the table sits at 512 KiB
and the owned share decides, the rule's buckets decode `-30%` (0.48 s against
0.68 s). At 20 bits -- a 4 MiB table, buckets kept whatever the share -- the
two forms tie (0.330 s against 0.334 s): a near-uniform histogram over 2^20
slots owns almost no bucket whole, which is the case the rule's own comment
calls "decodes the same either way". The rule stands as written.

**Threads past the machine's cores.** A request for more threads than the
machine has is now capped at what the machine has, which the four-core
measurement that proposed it (`+62%` encode, `+44%` decode at 16 threads on 4
cores) asked for. On this machine the capped request is indistinguishable
from the uncapped one on a two-attribute cloud (0.62 s both ways at a
4-core affinity), so the change is carried by the earlier measurement and
verified harmless here, not re-measured. Stream bytes do not depend on the
thread count, as before.

**The KD-tree coder's parallelizable share.** A phase timing on the urban
scan: quantizing the attributes, building the point vector and scanning the
bit lengths take 94 ms of a 1.9 s encode; the recursive walk and its entropy
coder take the rest, and each partition level depends on the one before it.
Parallelizing the coder therefore means parallelizing inside the walk --
per-level scans and median selection -- which is an architectural project on
a path upstream also runs single-threaded. Recorded as a candidate, not
attempted.

### Owed to the document itself

- ~~**Every bridge-measured C++ figure carries the `4.8x` patched-reference
  factor** described at the top.~~ The headline suite was re-taken against
  stock 1.5.7 and 1.5.9 on 2026-11-24; the current snapshot in
  `PERFORMANCE.md` uses 1.5.9. The older detailed bridge tables remain
  historical measurements.
- ~~**The `[Speed Snapshot]` headline is an average over the seeded sweep**,
  which could hide a family that was behind.~~ The new snapshot includes
  per-family ranges; every family is ahead on encode and decode against 1.5.9.

### Sweeps worth widening

- The write-only-field sweep that found `point_to_vertex_map` and
  `init_face_input_indices` was a single-line regex over `self.<field>` in
  `draco-core` alone; it produced one false positive from a read that spanned
  a line break. A multi-line-aware version, run over the other crates and over
  locals rather than only fields, has not been run.
- The dead diagnostic block in the constrained multi-parallelogram encoder was
  found by grepping debug *comments*, not systematically. "Computation whose
  result is never observed" has the same blind spot as write-only state --
  neither the `dead_code` lint nor a profile can see it -- and no general
  detector for it exists here.

## KD-Tree Encode: Fused Axis Scan And `dim == 3` Partition

2026-12-09, AMD Ryzen AI 7 350, single-threaded `--release` (`draco-core` over
`7f6064f0`), safe Rust (`unsafe_code = "forbid"`).

Two changes in `crates/draco-core/src/dynamic_integer_points_kd_tree.rs`:

1. **`PointDVector::partition` and `swap_points` `dimension == 3` fast path.**
   Re-slices `self.data.as_chunks_mut::<3>().0[begin..end]` as `&mut [[u32; 3]]`
   and dispatches `axis` (`0 | 1 | 2`) to a const-generic helper using
   `iter().position` / `iter().rposition` + `pts.swap(0, back)`. Keeps the exact
   two-ended scan permutation required for byte parity with Google Draco's
   `std::partition`, while eliminating per-step stride multiplication and bounds
   checks.
2. **Fused single-pass axis scan in `DynamicIntegerPointsKdTreeEncoder::get_and_encode_axis`.**
   At `compression_level == 6` (`size >= 64`), replaces `dimension` separate
   passes over `begin..end` (each indexing via `points.point(p)[i]`) with a
   single sequential pass: a register-unrolled `as_chunks::<3>().0` loop with
   branchless `u32::from(coord < split)` counters for `dim == 3`, and a single
   `chunks_exact(dim)` pass using a reusable `splits: Vec<u32>` buffer for other
   dimensions.

200,000-point synthetic clouds (`qp = 14`, median of 7 runs after 1 warm-up;
FNV-1a hashes of the encoded bitstreams matched before and after on every row):

| Case | Before (ms) | After (ms) | Change | Bytes | Bitstream identical |
| --- | ---: | ---: | ---: | ---: | --- |
| `PointCloudEncoder` `dim=3`, `speed=0` (`cl=6`) | `25.79` | `22.42` | `-13.1%` | `611,223` | yes (`1b13a4ec952c9066`) |
| `PointCloudEncoder` `dim=3`, `speed=5` (`cl=5`) | `22.61` | `20.49` | `-9.4%` | `609,134` | yes (`2f73b6a4b312c256`) |
| `PointCloudEncoder` `dim=3`, `speed=8` (`cl=2`) | `22.10` | `20.43` | `-7.6%` | `611,002` | yes (`c5fb0b0069a914db`) |
| `PointCloudEncoder` `dim=6`, `speed=0` (`cl=6`) | `40.09` | `38.99` | `-2.7%` | `1,211,138` | yes (`b373bd50e63be295`) |
| `PointCloudEncoder` `dim=6`, `speed=5` (`cl=5`) | `29.06` | `29.57` | `+1.8%` (noise) | `1,265,874` | yes (`be72716ff0dc757a`) |
| Raw `DynamicIntegerPointsKdTreeEncoder` `dim=3`, `cl=6` | `23.19` | `20.10` | `-13.3%` | -- | yes (`b8bd8f051ccd44bc`) |

Verdict: **landed**.

## `compress_primitive` Per Call: What A Scene Pays Each Time

2026-12-11, AMD Ryzen AI 7 350, single-threaded `--release`, draco-gltf with
all features. three.js's `dungeon_warkarma.glb` (8.0 MB, 798 primitives,
860 kB of JSON), every primitive compressed in turn, as the web converter
calls `compressPrimitive` once per primitive.

`compress_primitive` cloned the whole `Import` to roll back to, so a scene
paid for its buffers and its document once per primitive. Measured in one
process, each component repeated 798 times beside the real loop:

| Per call, repeated 798 times | Total |
| --- | ---: |
| `Import::clone` (document and buffers) | `5.9 s` |
| `Document::clone` alone (a tree after the first edit) | `4.9 s` |
| `Document::validate` | `1.7 s` |
| all 798 compressed, Draco-only | `14.5-15.4 s` |
| all 798 compressed, Fallback (no compaction) | `12.4 s` |

The buffers were the small part: `5.9 - 4.9 = 1.0 s`, 1.3 ms a call. Only
appends and a whole-vector replacement by compaction ever touch them, so
`compress_primitive` now keeps the document alone, truncates the buffers on
failure, and has compaction hand back the vector it replaced. The loop
measured 14.5-14.9 s after against one run of 15.4 s before; that difference
is inside the run-to-run spread of the clone row (`5.86-6.33 s`), so the
component figure is the measurement, not the loop.

What stays is per call and grows with the document: cloning the tree, about
6.1 ms here, and validating it, about 2.2 ms, together roughly half of each
call. Neither goes without compressing many primitives in one call -- one
clone, one validation, one compaction -- which is an API change across
draco-gltf and gltf-wasm, not a fix to this function.

Verdict: **landed** (the buffer copy); the document cost is open.

## Point-Cloud POSITION Bounds Off The Packed Bytes

2026-12-11, AMD Ryzen AI 7 350, single-threaded `--release`, draco-gltf from
`98a1281f`. A generated cloud of uniform random `Float32` VEC3 positions in
`[-50, 50)`, encoded through `encode_point_cloud_primitive` -- encode, decode
of the stream just written, and the POSITION bounds the accessor declares from
that decode. Medians of 7 encodes and 31 bounds passes, the two bounds passes
interleaved on the same decoded attribute; the probe is on branch
`probe/gltf-position-bounds-probe`.

The bounds pass read a component at a time: `mapped_index` per point, checked
offset arithmetic and a `DataType` dispatch per component. A decoded POSITION
is packed `Float32` VEC3 under identity mapping, which reads straight off the
bytes as 12-byte chunks:

| 200,000 points | encode + decode + bounds | bounds, general | bounds, packed |
| --- | ---: | ---: | ---: |
| unquantized (sequential, raw floats) | `3.05 -> 2.38 ms` | `0.70 ms` | `0.146 ms` |
| 14-bit, sequential | `8.98 -> 8.32 ms` | `0.62 ms` | `0.131 ms` |
| 14-bit, kd-tree (the auto choice) | `27.8 ms`, unresolved | `0.64 ms` | `0.131 ms` |

At one million points the shares hold: unquantized `13.2 -> 10.8 ms`, 14-bit
sequential `44.7 -> 42.3 ms`, kd-tree `~2%` of `146-215 ms`. The unquantized
row is the crate's default -- `QuantizationBits::default()` quantizes nothing
-- and there the bounds were a quarter of the whole call. The packed pass
compares as `f32` and widens after, which is exact and monotonic, so its
bounds equal the general pass's; a test holds the two equal over NaN and
infinities and sends any other layout, an explicit point map or a short buffer
to the general pass. The before and after encode columns are separate runs;
the bounds columns are the controlled comparison, and the encode difference
matches their difference.

Verdict: **landed**.

## The Whole Suite Re-Taken After The Point-Cloud Rounds

2026-12-11, `0fa13ff9`, AMD Ryzen AI 7 350, Windows, rustc 1.100.0, stock C++
Draco 1.5.9 built with MSVC 19.44.35223.0 (`/O2 /Ob2`), C zstd 1.5.6. Every step
of `tools/perf-suite`, 986 rows, every compared output equal, against the 1.5.9
run of 2026-11-24 at `180b9de7` that the Speed Snapshot quotes. That run's C++
build no longer exists; this one is the same tag, compiler and flags, so its columns
are a like build rather than the same binary.

Taken after the kd-tree encode round and the point-cloud bounds round, to see
whether anything moved that no headline figure was watching. Nothing did.
Per-cell ratios agree with 2026-11-24 within the run-to-run spread everywhere:
named models `1.62-1.95x` at speed 4 against `1.58-1.99x`, the encode/decode
matrix, both grid bridges, the real models, KTX2 (`0.68x` and `0.89x` of the
reference's time against `0.69x` and `0.88x`), and the point clouds against
the run of an hour before (sequential `3.50x` / `3.16x` against `3.65x` /
`3.09x`, kd-tree within `0.01x`). Zstd, skipped on 2026-11-24, reads `3.37x`
C's time against the `3.2x` of 2026-10-10.

One cell looked like a change and is not. The seeded sweep's speed-1 encode
read `2.74x` against `1.73x`:

| Speed 1 encode, `us`/1k faces | grid | fan | ribbon | torus |
| --- | ---: | ---: | ---: | ---: |
| 2026-11-24, C++ / Rust | `344` / `210` | `1,309` / `141` | `380` / `252` | `431` / `252` |
| 2026-12-11, C++ / Rust | `363` / `208` | `1,108` / `140` | `627` / `357` | `652` / `371` |

The sweep runs speed by speed, family by family. Speed 0 and speed 1's first
two families match the old run on both sides; from speed 1's ribbon on, both
sides are about 1.5 times slower together, at the same point in all three
runs. The per-family ratios stayed where they were (`1.75x`, `7.9x`, `1.76x`,
`1.76x`). The table divides the median of the C++ column by the median of the
Rust column rather than taking the median of the ratios, and with the 12
meshes split between two speeds the two medians landed on different meshes.

What slowed it, taken one suspect at a time with the sweep binary alone,
`profile_seeded_mesh_sweep`, about 19 s a run:

| Run | Other load | grid s5 | ribbon s1 | torus s1 | fan s5 |
| --- | --- | ---: | ---: | ---: | ---: |
| 2026-11-24, unpinned | -- | `118` / `60` | `378` / `248` | `433` / `251` | `1,218` / `59` |
| suite, unpinned | none of this session's | `171` / `95` | `598` / `364` | `662` / `409` | `1,547` / `87` |
| quiet, unpinned | 10% of 16 threads | `195` / `91` | `595` / `354` | `650` / `368` | `1,467` / `85` |
| CPUs 0-7 | same | `176` / `87` | `522` / `351` | `662` / `372` | `1,527` / `92` |
| CPUs 8-15 | same | `176` / `87` | `606` / `374` | `664` / `379` | `1,475` / `86` |
| CPU 0 alone | same | `120` / `61` | `390` / `238` | `447` / `254` | `1,041` / `62` |

(C++ / Rust, median `us` per 1k faces over the family's meshes, one run each;
for the two suites, their first of three.)

Parallel load is not it. While the suite ran this session only read files, and
no other session was active. The quiet run logged every process's CPU time and
the machine's load each second: no other process took more than 1.6 s of CPU
over 27 s, the machine sat at 5-13%, and the slowdown reproduced at the same
point. Restricting the thread to either half of the logical CPUs did not cure
it; pinning it to one did. On CPU 0 the core held `253%` of base clock from
the first second to the last, the run took 14 s instead of 19, and every cell
came back to the 2026-11-24 figures. Which part of an unpinned run costs the
time -- the move to a compact core, or a core the thread lands on running at a
lower clock -- was not separated; the 2026-11-24 run was unpinned too and did
not show it, so it is intermittent.

The point clouds re-taken on CPU 0 ran about 1.45 times faster on both sides
than the suite's unpinned step, the kd-tree ratios within `0.04x` of it; the
sequential encode, `3.65x` unpinned, read `3.22x`, the one ratio the
unpinned run had inflated.

Change: the suite now pins itself to one logical CPU once its builds are done,
and its steps inherit that (`62833824`; `--cpu <n>`, `--no-pin`, recorded in
`meta.json` and stated in the report). Re-taken whole, pinned, at `62833824`.
Every step 14 s per sweep run, every compared output equal, all 88 sweep cells
for Rust (`1.62x`-`19.53x` encode, `1.20x`-`2.12x` decode), the sweep summary
`1.73x`-`3.23x` encode and `1.27x`-`2.06x` decode against 2026-11-24's
`1.67x`-`3.14x` and `1.30x`-`2.02x`.

Verdict: **landed** -- the pinning. `PERFORMANCE.md` now quotes the pinned
sweep and point clouds, and says why the suite pins.

## KTX2 UASTC To EAC: Slower Under rustc 1.100

2026-12-11, `62833824`, AMD Ryzen AI 7 350, Windows, pinned to CPU 0.

Re-quoting `PERFORMANCE.md` from the pinned suite run moved KTX2's UASTC
figure from `0.82x` of the reference's time (2026-10-10, rustc 1.99.0) to
`0.89x`; the suite had read `0.88x` since 2026-11-24, already on rustc
1.100.0. Nearly all of it sat in two targets, EAC R11 `0.76x` to `0.92x` and
EAC RG11 `0.75x` to `0.89x`, and on our side: our time rose while the
reference's fell with the rest of the run. Between the two runs
`draco-texture` changed only by a clippy commit (`4c40342a`) touching BC7 and
ASTC, neither on the EAC path.

The same tree built twice, `tools/basis-cpp-oracle --example speed`, rustc
1.99.1 and 1.100.0 into separate target directories, run alternately (A B B A,
twice) on CPU 0. Medians of four runs, our time:

| UASTC target | rustc 1.99.1 | rustc 1.100.0 | change |
| --- | ---: | ---: | ---: |
| EAC R11 | `3.62 ms` | `4.24 ms` | `+17.2%` |
| EAC RG11 | `4.47 ms` | `5.07 ms` | `+13.4%` |
| ASTC | `2.05 ms` | `1.94 ms` | `-5.2%` |
| all nine | `30.4 ms` | `31.7 ms` | `+4.4%` |

Every other target of either codec moved 2% or less; the reference, compiled
by MSVC in both builds, held within 1.3%, and the four runs of each build
spread under 1% on the EAC targets. Which function the codegen diverged in was
not looked at.

Verdict: **diagnostic** -- a compiler regression on one path, not a change in
the source. `PERFORMANCE.md` quotes `0.89x` and says why; the next
round gets 1.99's speed back under the current compiler.

## KTX2 UASTC To EAC: Sixteen-Bit Keys

2026-12-11, `fd7aac86`, AMD Ryzen AI 7 350, Windows, rustc 1.100.0, pinned to
CPU 0.

Where the previous round's 17% went. A probe looping only our UASTC
transcode over the three UASTC fixtures (Zstd undone beforehand, as `speed`
does) reproduced it, EAC R11 3.64 against 4.28 ms with BC4 as a control that
held. AMD uProf, time-based, 300 passes each: `uastc_to_eac_r11::pack` 4.37 s
under 1.99.1 and 5.35 s under 1.100.0, about 70% of the difference;
`unpack_block` took 0.16 s more, and 1.100.0 stopped inlining `unquantize`
(0.17 s on its own).

`pack`'s assembly is the same length under both, 1,311 instructions, and its
hot loop the same 589: vectorized four texels wide, the same instructions,
different stack slots. The loop keeps sixteen broadcast vectors live, eight
restored values per table clamped and unclamped, in sixteen `xmm` registers,
and the key it minimizes, `distance << 3 | step`, is a 32-bit unsigned value
that baseline SSE2 has no minimum for, so each comparison is a sign flip
and a signed compare. What the two compilers spill where decides the speed.

Rather than coax one register allocation out of the compiler, the search
changed shape. A restored value lies in `-225..=480`, so a key is at most
3,847 and fits an `i16`; the eight keys of one texel and table are one
register, `pminsw` is baseline SSE2, and the restored values are built once
per table rather than inside the texel loop. An exhaustive test runs the new
search against the 32-bit one over every table the packer uses, every
multiplier and base, every value, clamped and not (seen red with the `abs`
removed), and the 20 UASTC EAC goldens hold.

`tools/basis-cpp-oracle --example speed`, both builds by rustc 1.100.0, A B B A
twice on CPU 0, medians of four:

| UASTC target | before | after | change | ratio before | ratio after |
| --- | ---: | ---: | ---: | ---: | ---: |
| EAC R11 | `4.26 ms` | `2.54 ms` | `-40.3%` | `0.92x` | `0.55x` |
| EAC RG11 | `5.09 ms` | `3.32 ms` | `-34.8%` | `0.89x` | `0.58x` |
| all nine | `31.85 ms` | `28.46 ms` | `-10.7%` | `0.89x` | `0.79x` |

The ranges of the two builds do not overlap on either EAC target, and the
reference held within 0.9%. Every other target moved 1.3% or less, except UASTC
to ASTC, `1.95` to `2.05 ms` (`+5.2%`), on a path that does not call `pack`;
`2.05 ms` is also what it took under rustc 1.99.1, so that path sits on a
layout edge, not on this change. The probe built with 1.99.1 takes 2.47 ms
on EAC R11 against 2.55 under 1.100.0: the compilers now differ by the 3% that
`unpack_block` and `unquantize` account for. The WebAssembly build was not
measured.

Verdict: **landed**. `PERFORMANCE.md` and
`crates/draco-texture/STATUS.md` quote the new figures.

## Varint Face Indices: A Layout Edge Two Calls Deep

2026-12-12, `e1e41761`, AMD Ryzen AI 7 350, Windows, rustc 1.100.0, pinned to
one CPU at high priority; release profile (`codegen-units = 1`, fat LTO).

Checking whether the three `draco-core` commits of the day (`8f9937fb`,
`78952ab1`, `e1e41761`) cost decode time, a probe binary decoding one stream in
a loop was built at `125d8a22` and at `e1e41761`. Six streams, fifteen rounds
with the arm order rotated, best-of-N per run, median of the per-round ratios.
Nothing slowed. One stream read faster: a synthetic sequential mesh with raw
connectivity, 200,000 points and 400,000 faces, so every index a varint (the
encoder writes that layout for a sequential mesh of 65,536 to 2^21 points
unless `compress_connectivity` is set): `5.29` to `4.99 ms`, `-5.8%`, spread
`[-5.95, -5.62]`. The same raw path with `u16` indices held at `+0.04%`.

Where it came from, against the earlier build, both measured in one run:

| arm | change from `125d8a22` | varint indices | `u16` indices |
| --- | --- | ---: | ---: |
| after | the three commits | `-5.82%` | `-0.29%` |
| check only | the tenth-byte check `e1e41761` added to `decode_varint` | `-5.33%` | `-0.16%` |
| pad, 4 ops | a never-called `#[inline(never)]` function reached from `MeshDecoder::decode` | `-7.01%` | `+0.21%` |
| pad, 37 ops | the same, longer | `-6.96%` | `-0.18%` |
| copy | the `125d8a22` binary again | `+0.04%` | `+0.19%` |

The padded builds do not touch the index loop and are the fastest of all, so
the earlier build is the slow one. In the disassembly the index loop of
`125d8a22` and of the check-only build is the same instruction for
instruction, `decode_varint` sits at the same address with the same hot path
(the check lands on the tenth-byte branch, never taken here), and the only
difference is that the loop head moved 16 bytes. That alone is worth about 5%.
**This loop has a layout band of about 7%**; the `u16` loop beside it, under 1%.

Why this loop: at `e1e41761` each index costs two calls. The `read_index`
closure in the raw varint branch of `decode_connectivity` is not inlined, it
returns its `Result<u32, DracoError>` through memory, and it calls
`decode_varint`, also out of line (42 callers, its ten-byte loop unrolled),
which stores the buffer position back after every byte. At `125d8a22` the
closure was inlined and the cost was one call; a different inlining decision,
not a source change on the path, moved it.

Two levers, each with a padded twin to read its layout sensitivity, all from
`e1e41761`, fourteen rounds:

| arm | varint indices | `u16` indices |
| --- | ---: | ---: |
| HEAD padded | `+0.14%` | `+3.45%` |
| `-C llvm-args=-align-loops=64` | `+0.57%` | `+0.52%` |
| the same, padded | `+0.59%` | `-0.34%` |
| indices read in place | `-57.19%` | `+3.88%` |
| the same, padded | `-57.32%` | `+0.09%` |
| HEAD again | `-0.01%` | `+0.56%` |

Loop alignment buys nothing, and it is a flag a library cannot set for its
users anyway. Reading the indices in place does: the branch takes
`remaining_data()`, decodes each varint with an `#[inline(always)]` reader
over the slice and a local cursor (the same per-byte checks as
`decode_varint`, errors built in `#[cold]` functions), checks it against
`num_points`, and advances the buffer once after the loop. `4.99` to
`2.14 ms`, and its padded twin agrees to `0.1%`, so the layout edge goes with
the calls. The decoded faces hash the same as HEAD's on the varint, `u16` and
Edgebreaker streams, and a truncated stream is refused with the same error.
The `u16` column moves with the padding, not with the change; see below.

As landed, the reader builds its out-of-range error through
`ensure_index_names_a_point`, now `#[inline]`; re-measured against the
commit before it, fourteen rounds:

| arm | varint indices | `u16` indices | Edgebreaker, no seams |
| --- | ---: | ---: | ---: |
| landed | `-57.28%` (`4.98` to `2.13 ms`) | `+4.26%` | `-0.30%` |
| landed, padded | `-57.54%` | `+0.08%` | `+1.44%` |
| before again | `+0.12%` | `+0.11%` | `+1.19%` |

The `u16` loop is untouched and the same code in both landed builds; one reads
`+4.3%` and its padded twin `+0.1%`, so that loop sits on a layout edge of its
own (`set_faces_from_le_u16_indices`, `0.72 ms` here), which the earlier
padded HEAD also showed at `+3.45%`.

Verdict: **landed** -- the day's commits did not change decode speed, and the
`-5.8%` was code layout; reading the varint indices in place takes `57%` off
that path and its layout sensitivity with it.

## Calls Left In Per-Element Loops: The Varint Case Was The Only One

The question after the varint round: does the core have other loops that pay
a call per element the way the varint face indices did? Found from the
release binary rather than from the source, since what matters is what the
inliner did: a decode-and-encode harness built with fat LTO and one codegen
unit, its map file for symbols, and the disassembly searched for `call`s that
fall inside a backward jump's span in the same function -- the calls a loop
makes on every pass.

Nearly all of them are error paths: `format!`, `String`, `DracoError::new`,
the slice-index panic. What does run per element:

- **Decode.** The plain parallelogram predictor calls
  `compute_parallelogram_prediction` (`608 B`) once per vertex: the predictor
  of positions at speeds 2 to 7. The geometric-normal predictor calls
  `position_for_vertex` four times per point, the octahedral transforms
  `compute_original_value` once per value, and the deprecated texture
  coordinate scheme `read_component_as_f32` nine times per value. The
  kd-tree's bit reads, the rANS symbol runs and the multi-parallelogram
  predictors are already inlined.
- **Encode.** The kd-tree encoder calls `encode_least_significant_bits32`
  of its direct and rANS bit encoders out of line, per node and per point's
  remaining bits. The sequential connectivity writer is inlined.
- `MeshDecoder::decode` still calls `decode_varint` in loops, but per
  topology split, hole event and attribute decoder, not per face.

None of these has the varint reader's shape: there the per-element work was a
few instructions, behind two nested calls, with a `Result<u32, _>` returned
through memory. The parallelogram helper returns a `bool` in a register and
does several dependent loads; the others carry bodies of hundreds of bytes.
Two of them were clocked as the ones most likely to move, each with a padded
twin and a same-source control, from `941ed8d4`:

| arm | Edgebreaker, no seams | Bunny | Edgebreaker, seams | varint indices (control) |
| --- | ---: | ---: | ---: | ---: |
| `#[inline(always)]` on `compute_parallelogram_prediction` | `-0.45%` | `+0.05%` | `-0.24%` | `-0.03%` |
| the same, padded | `+0.46%` | `-0.26%` | `-0.17%` | `-0.14%` |
| HEAD padded | `-0.40%` | `-0.27%` | `+0.87%` | `+0.03%` |
| HEAD again | `+0.82%` | `+0.07%` | `-0.08%` | `-0.29%` |

Fifteen rounds, decode. Every cell is inside the control's spread; the Bunny
decodes to the same faces in both builds.

| arm | kd-tree encode, speed 10 | speed 5 | speed 3 |
| --- | ---: | ---: | ---: |
| `#[inline]` on both `encode_least_significant_bits32` | `+2.10%` | `+2.00%` | `+4.70%` |
| the same, padded | `+1.60%` | `+2.04%` | `+4.14%` |
| HEAD padded | `+0.02%` | `-0.37%` | `-0.04%` |
| HEAD again | `-0.02%` | `-0.38%` | `-0.04%` |

Ten rounds, a million points with 14-bit positions and 8-bit colours, the
output byte-identical. Inlining the bit encoders is slower at every speed and
in both layouts, so the call is the better form there; why was not traced.

Verdict: **null** -- the varint face indices were the one per-element loop
with a call to remove; the parallelogram helper inlined is flat and the kd-tree
bit encoders inlined are `2-4.7%` slower.

## Fixed Shifts for Varint Face Indices

2026-12-13, Windows, rustc 1.100.0, optimized with fat LTO. The strict
five-byte reader in `c958c7b5` regressed against `56740569`. Iterating over
five constant shifts gives the compiler a fixed bound and preserves both
the fifth-byte overflow check and the cursor on failure.

Decode a sequential 2.2 mesh with 400,000 raw faces, index i modulo the
point count, no attributes. One pinned CPU, five warmups, median of 15
decodes per process, all six build orders repeated five times. Median
times in ms for one codegen unit. Deltas are median paired time changes
against `56740569` with quartiles, rebuilding the library with eight
codegen units for the last column.

| Points | 56740569 | c958c7b5 | Fixed | 1 unit | 8 units |
|---:|---:|---:|---:|---:|---:|
| 60k (u16 control) | 0.696 | 0.698 | 0.696 | +1.0% [-1.9, +4.0] | +0.6% [-3.3, +3.2] |
| 70k | 1.735 | 2.363 | 1.535 | -10.4% [-12.9, -7.7] | -5.2% [-7.1, -3.5] |
| 200k | 1.793 | 2.466 | 1.572 | -12.2% [-13.2, -8.9] | -4.2% [-5.2, -2.6] |
| 1M | 1.813 | 2.495 | 1.580 | -11.8% [-14.1, -9.7] | -4.8% [-6.7, -2.0] |

Both builds recovered the loss. The magnitude depends on the build.
These measurements isolate connectivity and exclude attribute work.

## Writing Sequential Face Indices

2026-12-13, Ryzen AI 7 350, Windows, rustc 1.100.0. Compared the code
at `bb24af99` and `64dd3fb2` using the release `model_matrix` example,
speed 10, 10-bit positions, one logical CPU. Ten paired rounds, alternating
the order of the binaries, three iterations per operation after warmup.
Median paired time change and quartiles for the full Rust encode and decode.

| Grid | Encode | Decode |
| --- | ---: | ---: |
| 200 (u16 control) | -2.6% [-6.2, +6.6] | +1.1% [-3.3, +12.3] |
| 257 | -17.9% [-20.4, -8.6] | +0.2% [-2.0, +5.6] |
| 600 | -11.4% [-13.1, -8.3] | +1.4% [-0.4, +2.7] |
| 1200 | -11.9% [-13.4, -11.4] | +0.1% [-0.7, +1.1] |

An independent build with eight library codegen units and fat LTO
used the original height fields, reused the encoder and copied its
output into a vector. Thirty alternating pairs, each the median of
five encodes after warmup. Output hashes matched. The u16 control moved
+1.1% [-1.2, +2.8]. Grids 257, 600 and 1200 moved -15.9% [-16.7, -14.7],
-8.2% [-8.9, -7.7] and -10.0% [-10.4, -9.4] respectively.

The raw sequential path already validates every index. Below 2^21 points
the writer can reserve nine bytes per face and append each index in one
to three bytes. Reserving the upper bound can leave unused capacity when
most indices are small. The measurement covers both changes together.
The fixed-width branches are unchanged.

All 2^21 indices matched the generic writer. The separate `perf-suite`
run at `3c0a136a` also compared the three complete grid streams against
C++ Draco 1.5.9 outside the timed loop. See the large sequential table
in [PERFORMANCE.md](PERFORMANCE.md#large-sequential-meshes-varint-indices).

## Traversal and KD-Tree Bit Streams

2026-12-13, same host, Rust sources at `3c0a136a`, optimized with fat LTO.
Twelve pairs per build, alternating order on one logical CPU, median of
five operations after warmup. Output hashes matched in every pair.

The first build used the existing symbol bit packer for standard EdgeBreaker
traversal, held the rANS decoder and accumulator locally during a multibit
read and transferred direct words in bulk. A 180 x 180 position grid at
speed 7 took -1.5% [-3.1, +0.4] relative to the original, with speed 4
at +0.2% [-2.1, +2.3]. This does not establish a gain for traversal.

For the KD-tree, 150,000 triples of 16-bit coordinates from the high bits
of an LCG (seed 1, multiplier 1664525, increment 1013904223, modulo 2^32).
The direct decoder read one slice and converted four-byte chunks from
little endian. The encoder copied the word slice on little-endian hosts.
The last build retained scalar writes if the target was in bit mode.
Median paired time changes in percent, encode / decode.

| Level | Combined, 1 codegen unit | Direct only, 8 units | Direct only, 1 unit |
| --- | ---: | ---: | ---: |
| 0 | -1.4 / -3.1 | -3.2 / -0.8 | -0.9 / -2.2 |
| 2 | -1.3 / -0.4 | -2.4 / -2.1 | -1.2 / -1.2 |
| 6 | -1.2 / -2.2 | -2.7 / -2.4 | -1.0 / -2.8 |

At level 2 the combined decode quartiles were [-1.5, +1.1]%. No separate
benefit from the rANS edit was established. In the direct-only builds
unrelated grid encodes moved by +3.3% (speed 10, eight units) and -2.0%
(speed 4, one unit). The small consistent reductions in KD-tree encode
time merit a closer look if that workload becomes a priority. No bit-stream
changes landed from this round.

## KD-Tree: Constant-Bit Skip, dim 3–6 Specialization, And IterMut Partition

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0). Safe Rust (`unsafe_code = "forbid"` in
`draco-core`). Measured over baseline `f479a4ad`.

Changes in `crates/draco-core/src/dynamic_integer_points_kd_tree.rs`:

1. **Constant-bit O(1) skip via `axis_or` / `axis_and`.** One linear pass
   computes per-axis bitwise OR and AND and verifies that all coordinates fit
   `bit_length`. Since upper `levels[axis]` bits equal `base[axis]` for every
   point in `[begin, end)`, testing `p[axis] < base[axis] + modifier` matches
   testing bit `modifier`: when `(axis_or[axis] & modifier) == 0` or
   `(axis_and[axis] & modifier) != 0`, `encode_walk` sets `split = end` or
   `begin` in O(1), and for `dim = 3..=6` `get_and_encode_axis` (`cl == 6`,
   `size >= 64`) returns immediately on `first_const == Some(0)` and scans only
   axis 0 on `first_const == Some(1)`.
2. **Const-dimension specialization for `dim = 3..=6` and `DoubleEndedIterator`
   partition.** `PointDVector::{partition, swap_points}` and
   `count_splits_fixed` cover `dim = 3, 4, 5, 6` via `as_chunks[_mut]::<DIM>()`,
   and `partition_fixed_axis` uses one `pts.iter_mut()` (`next` / `next_back` +
   `std::mem::swap`) instead of per-swap sub-slicing and bounds checks.
3. **Register leaf rotation.** `encode_walk` drops `self.axes` in the
   `num_remaining_points <= 2` leaf loop in favor of `(axis..dim).chain(0..axis)`,
   and `decode_leaf_fixed` assembles `dim = 3..=6` leaves in `[u32; DIM]`
   before `extend_from_slice` (decode speed is paired with the bit-reader
   and unpacking pass in the follow-up round).

200,000-point synthetic clouds (12-bit positions, median of 11 iterations on
CPU 0; FNV-1a hashes matched `f479a4ad` on every configuration):

| Case | `f479a4ad` (enc ms) | This commit (enc ms) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `20.84 / 16.70 / 16.14` | `19.13 / 15.79 / 15.20` | `-8.2 / -5.4 / -5.8%` |
| `lidar dim=4` (`xyz+u16`) speed 0 / 5 | `30.25 / 17.37` | `20.00 / 16.04` | `-33.9 / -7.7%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 | `51.48 / 30.19` | `26.02 / 25.86` | `-49.5 / -14.3%` |
| `lidar dim=5` (`xyz+u16+u8`) speed 0 / 5 | `28.74 / 19.74` | `21.42 / 17.71` | `-25.5 / -10.3%` |
| `pos+rgb dim=6` speed 0 / 5 | `36.24 / 21.61` | `25.46 / 20.63` | `-29.7 / -4.5%` |
| `raw kdtree dim=3` `bits=14` `cl=6 / 5 / 2` | `19.85 / 18.13 / 17.67` | `18.45 / 16.89 / 16.52` | `-7.1 / -6.8 / -6.5%` |
| `raw kdtree dim=4` `bits=14` `cl=6 / 5 / 2` | `26.06 / 20.71 / 20.29` | `19.89 / 17.80 / 17.45` | `-23.7 / -14.1 / -14.0%` |
| `raw kdtree dim=5` `bits=14` `cl=6 / 5 / 2` | `27.02 / 21.06 / 20.74` | `21.21 / 18.88 / 18.45` | `-21.5 / -10.4 / -11.0%` |
| `raw kdtree dim=6` `bits=14` `cl=6 / 5 / 2` | `28.05 / 21.70 / 21.51` | `21.43 / 19.26 / 18.77` | `-23.6 / -11.2 / -12.7%` |

Verdict: **landed**.

## DirectBitEncoder u64 Buffer And KD-Tree Identity Attribute Packing

2026-12-13, AMD Ryzen AI 7 350, Ubuntu WSL Callgrind (`Ir`) and Windows
(`rustc 1.100.0`, release LTO, one codegen unit). Measured over `063fd25d`.

Two changes across `crates/draco-core/src/direct_bit_encoder.rs` and
`crates/draco-core/src/kd_tree_attributes_encoder.rs`:

1. **`DirectBitEncoder` 64-bit accumulator.** Buffering written bits in
   `local_bits: u64` eliminates the `nbits <= remaining` word-crossing branch
   in `encode_least_significant_bits32` while preserving MSB-first bit masking.
2. **Identity mapping in `KdTreeAttributesEncoder`.** Skips allocating
   `point_ids` (`781.3 KiB` at 200k points) in
   `transform_attributes_to_portable_format` when an attribute is
   identity-mapped (also unlocking `AttributeQuantizationTransform`'s
   3-component fast path), and adds a direct `as_chunks::<4>` copy when one
   dense identity `Uint32` attribute fills `PointDVector`.

Callgrind instruction counts (200k-point clouds, 12-bit positions):

- `lidar dim=5` speed 5 (`cl=5`): `253.7M -> 241.8M` Ir (`direct_bit_encoder`
  `22.2M -> 14.9M`, `-32.9%`).
- `lidar dim=5` speed 0 (`cl=6`): `329.1M -> 317.8M` Ir (`direct_bit_encoder`
  `22.2M -> 15.0M`).
- `rgbd dim=4` (`rgba a=ff`) speed 5: `direct_bit_encoder` `20.4M -> 14.4M` Ir
  (`-29.8%`); total `333.4M -> 328.9M` Ir.

A nested multi-attribute `chunks_exact` packing loop in `encode_attributes`
was also measured in Callgrind and rejected (`+1.7M` to `+3.6M` Ir over the
per-point path on multi-attribute clouds); only the single-attribute identity
fast path was kept. Clock medians stayed within run-to-run spread on CPU 0;
keeping the changes for the `-781.3 KiB` allocation reduction and `-5M` to
`-12M` Ir drop.

Verdict: **landed**.

## DirectBitDecoder u64 Window And KD-Tree Unpacking

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `ea0f0e10`
(and end-to-end against `f479a4ad`).

Two changes across `crates/draco-core/src/direct_bit_decoder.rs` and
`crates/draco-core/src/kd_tree_attributes_decoder.rs`:

1. **`DirectBitDecoder` 64-bit two-word window.** `decode_least_significant_bits32`
   slices `self.bits.get(self.pos..)` once and extracts bits from
   `(u64::from(word_l) << 32) | u64::from(word_r)` whenever two words remain,
   removing the word-crossing branch and double `.get()` lookup while keeping
   last-word bounds rejection intact.
2. **Identity unpacking in `write_u32_components_from_decoded`.** When
   `target_attribute.is_mapping_identity()` and `stride == row_bytes`, checks
   the source and destination extents once up front instead of repeating
   `mapped_index`, checked arithmetic, and `.get()` / `.get_mut()` per point
   (with a flat `as_chunks_mut::<4>` pass for single-attribute `Uint32`).

200,000-point synthetic clouds (CPU 0 medians; FNV-1a outputs match `f479a4ad`
on every configuration):

| Case | Before (`ea0f0e10`, dec ms) | After (dec ms) | Change vs `ea0f0e10` | Change vs `f479a4ad` |
| --- | ---: | ---: | ---: | ---: |
| `lidar dim=4` (`xyz+u16`) speed 5 / 8 | `7.90 / 7.83` | `7.40 / 7.20` | `-6.3 / -8.0%` | `-4.5 / -4.8%` |
| `lidar dim=5` (`xyz+u16+u8`) speed 0 / 5 / 8 | `11.01 / 9.31 / 9.41` | `9.80 / 8.71 / 8.47` | `-11.0 / -6.4 / -10.0%` | `-7.3 / -5.4 / -5.6%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `13.67 / 11.91 / 11.73` | `12.29 / 11.27 / 10.94` | `-10.1 / -5.4 / -6.7%` | `-4.4 / -3.0 / -2.2%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 8 | `11.85 / 12.14` | `11.06 / 11.57` | `-6.7 / -4.7%` | `-3.5 / -1.9%` |
| `raw kdtree dim=4` `bits=14` `cl=5` | `5.90` | `5.19` | `-12.0%` | `-7.3%` |
| `raw kdtree dim=5` `bits=14` `cl=6` | `7.50` | `6.82` | `-9.1%` | `-8.6%` |
| `raw kdtree dim=6` `bits=14` `cl=6 / 2` | `8.19 / 6.99` | `7.37 / 6.26` | `-10.0 / -10.4%` | `-8.2 / -7.7%` |

Under Callgrind on `rgbd dim=4` (`rgba a=ff`) decode at speed 5: `222.5M ->
214.4M` Ir (`slice/index.rs` `13.2M -> 7.4M`, `direct_bit_decoder` `26.2M ->
24.6M`).

End-to-end cross-check against `draco-core 2.6.0` (`d5c2cf05`) in an external
RGB-D consumer harness on CPU 0 (200k points, byte-identical FNV-1a outputs,
27/27 unit tests passing): `rgbd_200k_kdtree_12b` moved `35.04 -> 28.60 ms`
(`-18.4%`), `lidar_200k_kdtree_12b` `22.44 -> 20.28 ms` (`-9.6%`), and
`xyz_200k_kdtree_12b` `19.21 -> 17.91 ms` (`-6.8%`), with 3 fewer allocations
(`-781.3 KiB`).

Verdict: **landed**.

## Reciprocal rABS Bit Write And Fixed FoldedBit32Encoder

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `a6290318`.

Two changes across `crates/draco-core/src/rans_bit_encoder.rs` and
`crates/draco-core/src/folded_bit32_coder.rs`:

1. **Alverson reciprocal step in `RAnsBitEncoder::end_encoding`.** Replaces
   the per-bit `self.state / l_s` hardware division on the rABS state's
   dependency chain with a two-entry `[RabsStep; 2]` lookup (`bit == 0` /
   `bit == 1`) precomputed once for `zero_prob in 1..=255` and
   `256 - zero_prob`, keeping `state` in a local register and reserving
   `AnsCoder` buffer capacity up front (`self.bits.len() * 4 + 8`). Verified
   bit-for-bit against `AnsCoder::rabs_desc_write` for every `p0 in 1..=255`
   across the state window (its edges, both sides of the renormalization
   bound, and a stride of 1021 through the rest).
2. **Fixed `[RAnsBitEncoder; 32]` array in `FoldedBit32Encoder`.** Replaces the
   heap `Vec<RAnsBitEncoder>` with `Box<[RAnsBitEncoder; 32]>` and slices
   `..nbits as usize` once per call instead of indexing per bit.

Also tested and rejected (`null` / `rejected`, not kept): an `active_count ==
1` O(1) early return inside `best_axis_fixed` (`dynamic_integer_points_kd_tree.rs`)
added `+9.6M` Ir on `rgbd` speed 0 (`429.6M -> 439.2M`) and `+10.6M` Ir on
`lidar` speed 0 (`317.8M -> 328.5M`) because nodes with `size >= 64` rarely
have one active axis while the extra checks disturbed loop unrolling.

200,000-point synthetic clouds (CPU 0 medians; FNV-1a outputs match `a6290318`
on every configuration):

| Case | `a6290318` (enc ms) | This commit (enc ms) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `19.13 / 15.87 / 15.06` | `18.48 / 15.06 / 14.22` | `-3.4 / -5.1 / -5.6%` |
| `lidar dim=4` speed 0 / 5 / 8 | `20.08 / 16.04 / 15.46` | `19.88 / 15.63 / 15.19` | `-1.0 / -2.6 / -1.7%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `26.14 / 26.12 / 24.34` | `25.23 / 24.93 / 23.23` | `-3.5 / -4.6 / -4.6%` |
| `lidar dim=5` speed 0 / 5 / 8 | `21.41 / 18.07 / 17.37` | `20.92 / 17.40 / 16.77` | `-2.3 / -3.7 / -3.5%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `25.86 / 21.25 / 20.33` | `25.19 / 20.49 / 19.61` | `-2.6 / -3.6 / -3.5%` |
| `raw kdtree dim=3..6` `cl=6` | `18.34 / 19.75 / 20.66 / 21.54` | `18.01 / 19.36 / 20.19 / 21.11` | `-1.8 / -2.0 / -2.3 / -2.0%` |
| `raw kdtree dim=3..6` `cl=5` | `16.79 / 17.77 / 18.27 / 19.09` | `16.42 / 17.32 / 17.90 / 18.88` | `-2.2 / -2.5 / -2.0 / -1.1%` |

Callgrind `Ir` is nearly flat (`rgbd` speed 5 `328.9M -> 325.9M`, `lidar`
speed 5 `241.8M -> 247.8M`) because `div` counts as one instruction while
costing serialized latency on real x86-64 hardware.

Verdict: **landed**.

## Direct KD-Tree Float32 Dequantization

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0). Safe Rust (`unsafe_code = "forbid"` in
`draco-core`). Measured over baseline `1a0acec1`.

Changes across `crates/draco-core/src/attribute_quantization_transform.rs` and
`crates/draco-core/src/kd_tree_attributes_decoder.rs`:

1. **Direct strided dequantizer (`inverse_transform_strided_u32`).** Dequantizes
   interleaved `[u32; total_dimensionality]` samples produced by the KD-tree
   decoder straight into the `Float32` target attribute via
   `DataBuffer::try_fill_with`, avoiding the intermediate 2.4 MB `Uint32`
   portable `PointAttribute` allocation and zero-fill per quantized float
   attribute, with an unrolled `num_components == 3 && total_dimensionality == 3 && offset == 0`
   fast path and a fallback for presized targets; a target whose stride is
   not the tight one is refused.
2. **Deferred allocation in `KdTreeAttributesDecoder`.** Removed the
   `quantized_portable_attributes` buffer, skipped pre-resizing `Float32`
   output attributes in `take_attribute_buffers` on the 2.3+ path (the
   pre-2.3 paths still size them fallibly before writing), and constructed a portable
   `Uint32` attribute lazily only when `set_skip_attribute_transform` is active.

200,000-point synthetic clouds (CPU 0 medians; decoded FNV-1a hashes match
`1a0acec1` on every configuration):

| Case | `1a0acec1` (dec ms) | This commit (dec ms) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `9.08 / 8.68 / 8.15` | `8.56 / 8.27 / 7.84` | `-5.7 / -4.7 / -3.8%` |
| `lidar dim=4` speed 0 / 5 / 8 | `8.81 / 7.43 / 7.21` | `8.34 / 6.90 / 6.69` | `-5.3 / -7.1 / -7.2%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `11.25 / 12.47 / 11.93` | `10.62 / 11.91 / 11.35` | `-5.6 / -4.5 / -4.9%` |
| `lidar dim=5` speed 0 / 5 / 8 | `9.89 / 8.66 / 8.31` | `9.40 / 8.08 / 7.89` | `-5.0 / -6.7 / -5.1%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `12.23 / 11.11 / 10.74` | `11.79 / 10.86 / 10.43` | `-3.6 / -2.3 / -2.9%` |

Under Callgrind on Linux, `rgbd` speed 5 `probe_decode_cloud` drops from
`214,399,495` Ir (`a6290318`, whose decode path is unchanged across encoder-only
`1a0acec1`) to `206,336,261` Ir (`-8.06M` Ir, `-3.8%`; `decode_attributes`
itself is `206,334,998` Ir, excluding the `1,263` Ir outer decoder wrapper),
eliminating `write_u32_components_from_decoded` from the quantized float path.

Verdict: **landed**.

## Bulk DirectBitDecoder, Fixed FoldedBit32Decoder, And rANS Normalization

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0). Safe Rust (`unsafe_code = "forbid"` in
`draco-core`). Measured over baseline `5c9b2404`.

Three changes across `crates/draco-core/src/direct_bit_decoder.rs`,
`crates/draco-core/src/folded_bit32_coder.rs`, and `crates/draco-core/src/ans.rs`:

1. **Bulk word loading and branchless `decode_next_bit` in `DirectBitDecoder`.**
   `start_decoding` reads the bit payload via one `decode_slice` +
   `as_chunks::<4>()` word conversion (`3.84M -> 0.14M` inclusive Ir in
   `start_decoding`), and `decode_next_bit` replaces two bounds checks and a
   branch on `num_used_bits == 32` with `self.bits.get(self.pos)?` plus
   `(used >> 5)` / `(used & 31)`.
2. **Fixed `[RAnsBitDecoder; 32]` array in `FoldedBit32Decoder`.** Mirrors
   `FoldedBit32Encoder` with `Box<[RAnsBitDecoder<'a>; 32]>` and iterates over
   `&mut self.folded_number_decoders[..nbits as usize]` once per call instead of
   `get_mut(i as usize)` on every bit (`-11.61M` Ir). Adding `#[inline]` to
   `RAnsBitDecoder::decode_next_bit` was tested separately and measured to
   `0` Ir difference under fat LTO, so it was omitted.
3. **Register-local offset and bounds elision in `AnsDecoder::read_normalize`.**
   Guards the refill loop behind `if self.state < self.l_base`, clamps
   `offset = self.buf_offset.min(self.buf.len())` once on entry, and steps
   with `checked_sub(1)`, proving `self.buf[offset]` in bounds (`-6.18M` Ir).

200,000-point synthetic clouds (CPU 0 medians; FNV-1a hashes
match `5c9b2404` on every configuration):

| Case | `5c9b2404` (dec ms) | This commit (dec ms) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `8.52 / 8.35 / 7.82` | `8.01 / 7.95 / 7.73` | `-6.0 / -4.8 / -1.2%` |
| `lidar dim=4` speed 0 / 5 / 8 | `8.32 / 6.95 / 6.67` | `8.13 / 6.60 / 6.54` | `-2.3 / -5.0 / -1.9%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `10.73 / 11.94 / 11.28` | `10.02 / 11.18 / 11.00` | `-6.6 / -6.4 / -2.5%` |
| `lidar dim=5` speed 0 / 5 / 8 | `9.40 / 8.14 / 7.78` | `8.81 / 7.80 / 7.73` | `-6.3 / -4.2 / -0.6%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `11.89 / 10.88 / 10.27` | `11.17 / 10.42 / 10.18` | `-6.1 / -4.2 / -0.9%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` | `4.87 / 5.34 / 6.03 / 6.38` | `4.71 / 5.09 / 5.58 / 5.98` | `-3.3 / -4.7 / -7.5 / -6.3%` |
| `raw kdtree dim=4` (`32b`) `cl=6 / 5 / 2` | `6.41 / 6.12 / 5.89` | `5.85 / 5.32 / 5.37` | `-8.7 / -13.1 / -8.8%` |

Under Callgrind on Linux, `rgbd` speed 5 `decode_attributes` drops from
`206,334,998` Ir (`5c9b2404`) to `185,684,664` Ir (`-20.65M` Ir, `-10.0%`).

Verdict: **landed**.

## Direct KD-Tree Float32 Quantization And Dense Attribute Packing

2026-12-13, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0). Safe Rust (`unsafe_code = "forbid"` in
`draco-core`). Measured over baseline `a787f279`.

Changes across `crates/draco-core/src/attribute_quantization_transform.rs`,
`crates/draco-core/src/kd_tree_attributes_encoder.rs`, and
`crates/draco-core/src/quantization_utils.rs`:

1. **Direct strided quantizer (`transform_strided_u32`).** Quantizes `Float32`
   attributes straight into interleaved `PointDVector` `u32` slots inside
   `KdTreeAttributesEncoder::transform_attributes_to_portable_format`,
   eliminating the intermediate `Uint32` portable `PointAttribute` allocation
   (2.4 MB at 200k 3D points), temporary byte serialization, and second-pass
   `read_as_u32` unpacking, with `#[inline(always)]` on
   `Quantizer::quantize_float` and specialized `as_chunks::<12>()` paths for
   dense identity 3-component attributes.
2. **Dense-identity integer packing and branchless `num_bits`.** Packed dense
   identity `Uint8`, `Uint16`, and `Uint32` attributes in
   `transform_attributes_to_portable_format` directly from slice chunks
   without `mapped_index` or `read_as_u32`, and replaced the per-element
   branching `leading_zeros` loop for `num_bits` with an auto-vectorizable
   bitwise OR fold (`32 - max_or.leading_zeros()`).

200,000-point synthetic clouds (CPU 0 medians; FNV-1a outputs match `a787f279`
on every configuration):

| Case | `a787f279` (enc ms) | This commit (enc ms) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `18.39 / 15.15 / 14.33` | `17.13 / 14.06 / 13.06` | `-6.9 / -7.2 / -8.9%` |
| `lidar dim=4` speed 0 / 5 / 8 | `19.66 / 15.78 / 15.03` | `17.85 / 14.04 / 13.47` | `-9.2 / -11.0 / -10.4%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `25.39 / 24.69 / 23.05` | `23.49 / 23.38 / 21.40` | `-7.5 / -5.3 / -7.2%` |
| `lidar dim=5` speed 0 / 5 / 8 | `21.27 / 17.85 / 17.25` | `19.19 / 15.53 / 14.92` | `-9.8 / -13.0 / -13.5%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `24.93 / 20.53 / 19.51` | `23.34 / 18.61 / 17.53` | `-6.4 / -9.4 / -10.1%` |

Under Callgrind on Linux, `rgbd` speed 5 `transform_attributes_to_portable_format`
drops `40,752,282 -> 29,220,820` Ir (`-11.53M` Ir) and `encode_attributes` drops
`284,342,623 -> 256,642,473` Ir (`-27.70M` Ir), cutting combined attribute
quantization, packing, and tree encoding from `325,094,905` to `285,863,293` Ir
(`-39.23M` Ir, `-12.1%`).

Follow-up note (2026-12-14, same machine and probe, byte-identical output):
two shapes in this code carry the speed. The three-component branch of
`transform_strided_u32`
slices its destination as `offset..offset + 3`: with a runtime end,
`copy_from_slice` no longer sees a constant length, and the transform stage
measured `0.96 -> 1.75 ms` on every cloud carrying positions. The dense packing
helper keeps a loop of its own for one-component attributes, at every width;
without it `lidar dim=5` transform measured `+0.08 ms`. A separate
`total_dimensionality == 3` branch beside the general three-component one
measured nothing (`0.93` against `0.96 ms`), and neither did writing
`quantize_xyz_chunk` with `std::array::from_fn`.

Verdict: **landed**.

## Batched KD-Tree Leaf Bit Coding And Bulk DirectBitEncoder Write

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `0f77189b`.

Changes across `crates/draco-core/src/dynamic_integer_points_kd_tree.rs`,
`crates/draco-core/src/direct_bit_decoder.rs`,
`crates/draco-core/src/direct_bit_encoder.rs`, and
`crates/draco-core/src/encoder_buffer.rs`:

1. **Batched 32-bit leaf bit coding (`dim = 3..=6`).** Added
   `DynamicIntegerPointsKdTreeEncoder::encode_leaf_fixed` and
   `DirectBitDecoder::decode_rotated_bits_32`: when a leaf's remaining bit
   widths across `DIM` axes total `1..=32` bits, the encoder packs all axes of
   a point into one `u64` accumulator and emits a single
   `encode_least_significant_bits32` call, and `decode_leaf_fixed` reads all
   axes from a single 64-bit window lookup, avoiding per-component `.chain()`
   iteration and repeated `DirectBitEncoder`/`DirectBitDecoder` state updates.
2. **Bulk word copy in `DirectBitEncoder::end_encoding`.** Added
   `EncoderBuffer::encode_u32_slice` (`bytemuck::cast_slice` on little-endian
   hosts) to flush `self.bits` in one contiguous slice extend instead of
   per-word `encode_u32` calls.

200,000-point synthetic clouds (CPU 0 medians; FNV-1a hashes match `0f77189b` on
every configuration):

| Case | Before (enc / dec ms) | After (enc / dec ms) | Change (enc / dec) |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `17.13 / 8.07`, `14.06 / 8.01`, `13.06 / 7.77` | `16.85 / 7.61`, `13.40 / 7.39`, `12.54 / 7.10` | `-1.6 / -5.7%`, `-4.7 / -7.7%`, `-4.0 / -8.6%` |
| `lidar dim=4` speed 0 / 5 / 8 | `17.85 / 8.23`, `14.04 / 6.62`, `13.47 / 6.66` | `17.03 / 7.40`, `12.95 / 6.10`, `12.46 / 5.88` | `-4.6 / -10.1%`, `-7.8 / -7.9%`, `-7.5 / -11.7%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `23.49 / 9.89`, `23.38 / 11.28`, `21.40 / 10.90` | `22.94 / 9.83`, `22.27 / 10.53`, `20.68 / 10.03` | `-2.3 / -0.6%`, `-4.7 / -6.6%`, `-3.4 / -8.0%` |
| `lidar dim=5` speed 0 / 5 / 8 | `19.19 / 8.86`, `15.53 / 7.76`, `14.92 / 7.63` | `18.44 / 8.55`, `14.86 / 7.71`, `13.99 / 7.57` | `-3.9 / -3.5%`, `-4.3 / -0.6%`, `-6.2 / -0.8%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `23.34 / 11.37`, `18.61 / 10.73`, `17.53 / 10.48` | `22.47 / 10.93`, `17.06 / 10.05`, `16.36 / 9.57` | `-3.7 / -3.9%`, `-8.3 / -6.3%`, `-6.7 / -8.7%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` (enc) | `16.43 / 17.35 / 17.96 / 18.70` | `15.78 / 17.00 / 17.63 / 18.16` | `-4.0 / -2.0 / -1.8 / -2.9%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` (dec) | `4.99 / 5.09 / 5.62 / 6.36` | `4.46 / 5.01 / 5.70 / 6.03` | `-10.6 / -1.6 / +1.4 / -5.2%` |

Under Callgrind on Linux (`cg-rgbd-dec 5` against `0f77189b`), total instructions
drop `501,475,148 -> 466,280,240` Ir (`-35.19M` Ir, `-7.0%`): `encode_points`
drops `255,938,753 -> 242,738,937` Ir (`direct_bit_encoder` `17.04M -> 8.38M`,
`-50.8%`), and `decode_attributes` drops `185,684,696 -> 163,689,495` Ir
(`-22.00M` Ir, `-11.8%`).

Verdict: **landed**.

## Const-Dimension KD-Tree Stack Walk

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `7e19d86f`.

Added `encode_walk_fixed<const DIM: usize>` and
`decode_walk_fixed<const DIM: usize>` (`DIM = 3..=6`) in
`crates/draco-core/src/dynamic_integer_points_kd_tree.rs`, keeping the generic
`row` / `SplitUndo` walks for other dimensions:

1. **Inline `[u32; DIM]` frame state (`FixedFrame` / `DecodeFixedFrame`).**
   For `dim = 3..=6`, tree depth is bounded by `DIM * bit_length <= 192`, so
   each frame stores `base: [u32; DIM]` and `levels: [u32; DIM]` directly
   without `SplitUndo` log unwinding, `row.split_at_mut(dimension)` slicing,
   or per-node bounds checks on `levels[axis]`.
2. **In-place right-child continuation and constant `DIM` axis step.** Preserves
   the exact DFS bit-for-bit order by pushing only `first_half` when both
   children are non-empty and continuing directly with `second_half` in local
   registers (`0` stack pushes/pops on single-child splits), and compiles
   `increment_mod(last_axis, DIM as u32)` with constant `DIM`.

200,000-point synthetic clouds (CPU 0 medians; FNV-1a hashes match `7e19d86f` on
every configuration):

| Case | `7e19d86f` (enc / dec ms) | This commit (enc / dec ms) | Change (enc / dec) |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `16.85 / 7.61`, `13.40 / 7.39`, `12.54 / 7.10` | `17.90 / 7.04`, `12.98 / 6.73`, `12.28 / 6.24` | `+6.2 / -7.5%`, `-3.1 / -8.9%`, `-2.1 / -12.1%` |
| `lidar dim=4` speed 0 / 5 / 8 | `17.03 / 7.40`, `12.95 / 6.10`, `12.46 / 5.88` | `17.45 / 6.94`, `12.62 / 5.75`, `12.24 / 5.61` | `+2.5 / -6.2%`, `-2.5 / -5.7%`, `-1.8 / -4.6%` |
| `rgbd dim=4` (`rgba a=ff`) speed 0 / 5 / 8 | `22.94 / 9.83`, `22.27 / 10.53`, `20.68 / 10.03` | `24.00 / 8.98`, `22.09 / 9.39`, `21.19 / 8.90` | `+4.6 / -8.6%`, `-0.8 / -10.8%`, `+2.5 / -11.3%` |
| `lidar dim=5` speed 0 / 5 / 8 | `18.44 / 8.55`, `14.86 / 7.71`, `13.99 / 7.57` | `19.48 / 8.21`, `14.83 / 7.44`, `14.17 / 7.18` | `+5.6 / -4.0%`, `-0.2 / -3.5%`, `+1.3 / -5.2%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `22.47 / 10.93`, `17.06 / 10.05`, `16.36 / 9.57` | `23.37 / 10.29`, `16.49 / 9.63`, `15.65 / 9.31` | `+4.0 / -5.9%`, `-3.3 / -4.2%`, `-4.3 / -2.7%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` (dec) | `4.79 / 5.46 / 6.72 / 7.11` | `4.41 / 5.04 / 5.99 / 6.40` | `-7.9 / -7.7 / -10.9 / -10.0%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` (dec) | `4.46 / 5.01 / 5.70 / 6.03` | `4.17 / 4.75 / 5.50 / 6.06` | `-6.5 / -5.2 / -3.5 / +0.5%` |

Under Callgrind on Linux (`cg-rgbd-dec 5`, which encodes then decodes a
200k-point cloud against `7e19d86f`), total instructions drop
`466,280,240 -> 407,231,132` Ir (`-59.05M` Ir, `-12.7%`): `encode_points`
drops `242,738,937 -> 210,784,617` Ir (`-31.95M` Ir, `-13.2%`), and
`decode_attributes` drops `163,689,495 -> 136,597,032` Ir (`-27.09M` Ir,
`-16.6%`). On `cg-rgbd 0` (`cl=6` encode only), `d36613cf` also executes fewer
instructions than `7e19d86f` (`377,365,796 -> 368,307,498` Ir, `-9.06M` Ir,
`-2.4%`), so the `+2.5..6.2%` speed-0 wall-clock slowdown above reflects larger
monomorphized code layout and run variance rather than extra dynamic work.

`encode_leaf_fixed` is `#[inline(never)]` (2026-12-14, byte-identical
output): its only caller is `encode_walk_fixed`, LLVM inlines it there, and
inlined, raw `cl = 5 / 2` encode measured `+4.0 / +5.2%` at dimension 6 and
`+2.3 / +3.4%` at dimension 3.

Verdict: **landed**.

## Hybrid cl=6 Single-Row Encode Dispatch

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `d36613cf`.

Tested gating `DynamicIntegerPointsKdTreeEncoder::encode_internal` with
`if self.compression_level != 6` so `cl=6` (`speed 0` and raw `cl=6`) would use
generic single-row `encode_walk` (`row`/`undo`) while keeping
`encode_walk_fixed` for `cl != 6` (`speed 1..=8`) and `decode_walk_fixed` for
all compression levels.

Re-benchmarked `d36613cf` (`encode_walk_fixed` for all `cl`) side-by-side in the
same Windows thermal run alongside the hybrid patch to separate binary effects
from run-to-run Windows spread relative to Round 121 (`17.90 ms` -> `18.18 ms`
on `xyz dim=3` speed 0; FNV-1a hashes unchanged):

| Case (`200k` points) | `d36613cf` (`encode_walk_fixed`) | Hybrid `cl=6` (`encode_walk`) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 (`enc ms`) | `18.18` | `19.14` | `+5.3%` |
| `lidar dim=4` speed 0 (`enc ms`) | `17.96` | `19.12` | `+6.5%` |
| `rgbd dim=4` (`a=0 / a=ff`) speed 0 (`enc ms`) | `23.02 / 24.27` | `24.50 / 25.80` | `+6.4 / +6.3%` |
| `lidar dim=5` speed 0 (`enc ms`) | `19.23` | `20.07` | `+4.4%` |
| `pos+rgb dim=6` speed 0 (`enc ms`) | `23.81` | `25.15` | `+5.6%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` (`enc ms`) | `18.20 / 19.62 / 20.75 / 21.40` | `18.79 / 20.26 / 21.55 / 22.08` | `+3.2..+3.9%` |
| `raw kdtree dim=4` (`32b`) `cl=6` (`enc ms`) | `21.06` | `21.87` | `+3.8%` |

Why the hybrid patch does *not* reproduce `7e19d86f`'s `cl=6` performance:
on `7e19d86f` (`cg-rgbd 0`), `encode_walk` was the sole walk for `dim = 3..=6`,
so LLVM inlined `get_and_encode_axis` and `partition` into `encode_walk`
(`377,365,796` Ir). Keeping `encode_walk_fixed<3..=6>` alive alongside
`encode_walk` prevents that inlining in the hybrid binary (`401,885,119` Ir on
`cg-rgbd 0` — **`+24.52M` Ir (`+6.5%`)** over `7e19d86f` and **`+33.58M` Ir
(`+9.1%`)** over `d36613cf`'s `368,307,498` Ir). Keeping `encode_walk_fixed`
for all compression levels is strictly faster at `cl=6` than the hybrid
dispatch.

Verdict: **rejected**.

## Inline cl=6 Axis Selection In Fixed KD-Tree Walk

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0) and Ubuntu WSL Callgrind (`Ir`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `ba67de94`.

In `DynamicIntegerPointsKdTreeEncoder::encode_walk_fixed<const DIM: usize>`,
`cl=6` previously called out-of-line `get_and_encode_axis` on every node —
spilling `cur.base` and `cur.levels` from registers to stack memory and
re-dispatching `match self.dimension` even on small nodes (`size < 64`, >95% of
all nodes). Replaced that call in `encode_walk_fixed::<DIM>` with:

1. An inline unrolled `1..DIM` minimum-level scan over `cur.levels` when
   `cur.end - cur.begin < 64`.
2. Direct `self.best_axis_fixed::<DIM>(...)` (`#[inline(never)]`) +
   `axis_encoder.encode_least_significant_bits32(4, best_axis)` when
   `cur.end - cur.begin >= 64`.

200,000-point synthetic clouds (CPU 0 medians against the same-session
`d36613cf`/`ba67de94` baseline; FNV-1a hashes match `origin/main` on every
configuration):

| Case (`200k` points) | `ba67de94` (`enc ms`) | This commit (`enc ms`) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 | `18.18` | `17.02` | `-6.4%` |
| `lidar dim=4` speed 0 | `17.96` | `17.84` | `-0.7%` |
| `rgbd dim=4` (`a=0 / a=ff`) speed 0 | `23.02 / 24.27` | `22.77 / 24.03` | `-1.1 / -1.0%` |
| `lidar dim=5` speed 0 | `19.23` | `18.86` | `-1.9%` |
| `pos+rgb dim=6` speed 0 | `23.81` | `23.51` | `-1.3%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` | `18.20 / 19.62 / 20.75 / 21.40` | `17.28 / 19.02 / 19.90 / 20.76` | `-5.1 / -3.1 / -4.1 / -3.0%` |
| `raw kdtree dim=4` (`32b`) `cl=6` | `21.06` | `20.47` | `-2.8%` |

Under Callgrind on Linux (`cg-rgbd 0`, toggled around `probe_encode_cloud`),
instructions drop `368,307,498 -> 326,927,524` Ir (**`-41.38M` Ir, `-11.2%`**
vs `ba67de94`, and **`-50.44M` Ir, `-13.4%`** vs `7e19d86f`'s `377,365,796` Ir),
with axis selection dropping `89.61M -> 55.82M` Ir and `encode_points` self
dropping `44.23M -> 40.70M` Ir. On `cg-rgbd-dec 5`, `encode_points` also drops
`210,784,617 -> 209,107,887` Ir (`-1.68M` Ir) while `decode_attributes` stays
unchanged at `136,597,032` Ir.

Verdict: **landed**.

## Fewer Per-Bit Branches In Binary rANS Bit Coders

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0, paired `B N N B` runs) and Ubuntu WSL
Callgrind (`Ir`, and `--branch-sim=yes` for mispredictions). Safe Rust (`unsafe_code = "forbid"` in `draco-core`).
Measured over `5ed5578b`.

Two symmetric changes across `crates/draco-core/src/ans.rs`,
`crates/draco-core/src/rans_bit_decoder.rs`, and
`crates/draco-core/src/rans_bit_encoder.rs`:

1. **No `Option` check and precomputed `prob_one` in `RAnsBitDecoder`.**
   Stores `ans_decoder: AnsDecoder<'a>` directly alongside `prob_one: u32`
   (`ANS_P8_PRECISION - prob_zero`, always in `1..=256` when started, `0` when
   inactive) and adds `AnsDecoder::rabs_desc_read_p1`. An inactive decoder has
   `state = 0`, `l_base = 0`, `prob_one = 0`, so `decode_next_bit` reads
   `false` there without checking an `Option` tag, and nothing subtracts `256 - prob_zero` on every bit (`decode_attributes`
   `125.09M -> 118.08M` Ir, `-7.01M` Ir, `-5.6%`).
2. **No branch on the bit value in `RAnsBitEncoder::encode_bit`.** Tracks only `one_count: u64`
   and derives `zero_count = total - one_count` in `end_encoding`, replacing
   the data-dependent `if bit { ... } else { ... }` branch with
   `let b = u32::from(bit); self.one_count += u64::from(b); self.local_bits |= b << self.num_local_bits;`
   (`-1.03M` basic blocks in `cg-rgbd-dec 5`, shrinking `RAnsBitEncoder` by 8
   bytes across all 33 encoders in `FoldedBit32Encoder`).

Paired `B N N B` Windows CPU-0 medians (`200k`-point synthetic clouds, mean of
two medians per binary; FNV-1a hashes identical to `5ed5578b` on every cloud):

| Case (`200k` points) | `5ed5578b` (`enc / dec ms`) | This commit (`enc / dec ms`) | Change (`enc / dec`) |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `17.12 / 6.97`, `13.21 / 6.71`, `12.35 / 6.57` | `16.98 / 6.82`, `12.46 / 6.53`, `12.09 / 6.28` | `-0.8 / -2.1%`, `-5.6 / -2.6%`, `-2.1 / -4.5%` |
| `lidar dim=4` speed 0 / 5 / 8 | `17.05 / 6.68`, `12.60 / 5.52`, `12.27 / 5.44` | `16.56 / 6.38`, `12.31 / 5.23`, `12.18 / 5.15` | `-2.9 / -4.4%`, `-2.3 / -5.1%`, `-0.8 / -5.3%` |
| `rgbd dim=4` (`a=0`) speed 0 / 5 / 8 | `21.99 / 8.87`, `22.52 / 9.29`, `20.86 / 9.04` | `21.60 / 8.66`, `21.45 / 9.14`, `20.96 / 8.76` | `-1.8 / -2.3%`, `-4.8 / -1.5%`, `+0.5 / -3.1%` |
| `rgbd dim=4` (`a=ff`) speed 0 / 5 / 8 | `23.34 / 8.86`, `22.57 / 9.45`, `20.75 / 8.75` | `23.15 / 8.71`, `22.19 / 9.22`, `21.07 / 8.77` | `-0.8 / -1.7%`, `-1.7 / -2.4%`, `+1.5 / +0.2%` |
| `lidar dim=5` speed 0 / 5 / 8 | `18.54 / 7.68`, `15.21 / 7.33`, `14.04 / 7.12` | `18.10 / 7.58`, `14.77 / 7.08`, `14.16 / 6.89` | `-2.4 / -1.3%`, `-2.9 / -3.5%`, `+0.9 / -3.2%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `23.30 / 10.15`, `17.48 / 9.55`, `16.12 / 9.23` | `22.75 / 10.07`, `16.67 / 9.39`, `15.86 / 9.21` | `-2.3 / -0.8%`, `-4.7 / -1.7%`, `-1.6 / -0.3%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` (`enc`) | `17.25 / 19.00 / 19.88 / 20.72` | `16.99 / 18.89 / 19.62 / 20.37` | `-1.5 / -0.6 / -1.3 / -1.7%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` (`enc`) | `15.89 / 17.14 / 17.65 / 18.30` | `15.70 / 16.92 / 17.35 / 17.94` | `-1.2 / -1.3 / -1.7 / -2.0%` |
| `raw kdtree dim=3..5` (`14b`) `cl=5` (`dec`) | `4.09 / 4.62 / 5.53` | `3.94 / 4.44 / 5.42` | `-3.7 / -4.0 / -1.9%` |

Under Callgrind on Linux (`cg-rgbd-dec 5`, toggled around `probe_*`), total
instructions drop `360,751,696 -> 354,685,890` Ir (`-6.07M` Ir, `-1.7%`):
`decode_attributes` drops `125,093,510 -> 118,081,459` Ir (`-7.01M` Ir,
`-5.6%`), while `encode_bit` removes `1.03M` basic blocks (`+0.95M` Ir from
unconditional shift).

The two halves gain for different reasons, by Callgrind's branch simulator at
speed 5 (a model predictor, not this CPU's; conditional branches `Bc`,
mispredicted `Bcm`):

| Run | `Bc` | `Bcm` | `Ir` |
| --- | ---: | ---: | ---: |
| `cg-rgbd 5` encode | `39.06M -> 38.04M` | `3,953,525 -> 3,761,887` (`-4.8%`) | `+0.95M` |
| `cg-xyz 5` encode | `26.87M -> 26.29M` | `2,542,724 -> 2,376,942` (`-6.5%`) | `+0.64M` |
| `cg-rgbd-dec 5` decode | `14.98M -> 13.96M` | `973,390 -> 970,935` (`-0.3%`) | `-7.01M` |

The encoder executes more instructions and is faster because the bit-value
branch it drops was a poorly predicted one: in `encode_number`, where
`encode_bit` is inlined, mispredictions fall `269,785 -> 33,768` on
`cg-rgbd` and `224,733 -> 18,146` on `cg-xyz`. The decoder's `Option` check
was predicted almost perfectly; its gain is the `7.01M` instructions.

Verdict: **landed**.

## Inline cl=6 Axis Selection In Fixed KD-Tree Decode

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0, paired `B N N B` runs) and Ubuntu WSL
Callgrind (`Ir`). Safe Rust (`unsafe_code = "forbid"` in `draco-core`).
Measured over `6f6fc39f`.

In `DynamicIntegerPointsKdTreeDecoder::decode_walk_fixed<const DIM: usize>`:

1. **Inline `cl == 6` axis selection via `shallowest_axis`.** Mirrors the
   encoder's Round 123 fix: uses `shallowest_axis(&cur.levels)` directly when
   `num_remaining_points < 64` and reads the 4-bit axis stream directly (with
   `(best_axis as usize) >= DIM` bounds check) when `>= 64`, avoiding the
   out-of-line `get_axis` call and `&cur.levels` spill on every node.
2. **No `child_levels` copy.** `cur.levels[axis_idx] += 1` updates the node
   in place instead of copying `[u32; DIM]` before the single-child branches.

The two per-node checks `num_remaining_points <= num_points` and
`num_decoded_points <= self.num_points`, runtime checks in C++, are
`debug_assert!` here. Both hold by construction (a split's halves sum to its
points; leaves split the points without overlap), and as runtime checks they
cost instructions. Callgrind on Linux, `probe_decode_cloud`, runtime checks
against `debug_assert!`:

| Run | `Ir` | `Bc` | `Bcm` |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 | `+0.07M` (`+0.1%`), `+0.35M` (`+0.4%`) | `+0.66M`, `+0.67M` | `+3.9k`, `-7.6k` |
| `rgbd dim=4` speed 0 / 5 | `+1.36M` (`+1.2%`), `+2.01M` (`+1.7%`) | `+0.91M`, `+1.03M` | `+76.0k`, `+25.0k` |
| `lidar dim=5` speed 0 / 5 | `+1.37M` (`+1.4%`), `+0.85M` (`+0.9%`) | `+0.56M`, `+0.53M` | `+84.7k`, `+134.9k` |
| `pos+rgb dim=6` speed 0 / 5 | `+1.96M` (`+1.5%`), `+2.00M` (`+1.7%`) | `+0.75M`, `+0.77M` | `-32.3k`, `-58.9k` |

On the clock the difference stays inside the runs' own spread (`B A A B B A`
CPU-0 runs: point-cloud decode `-4.1..+0.3%`, raw KD-tree `-3.8..+4.2%`,
the untouched mesh decode `-1.0..+1.8%`), so the instruction count decides.

Paired `B N N B` Windows CPU-0 medians (`200k`-point synthetic clouds, mean of
two medians per binary; output identical to `6f6fc39f`):

| Case (`200k` points) | `6f6fc39f` (`dec ms`) | This commit (`dec ms`) | Change |
| --- | ---: | ---: | ---: |
| `xyz dim=3` speed 0 | `6.79` | `6.55` | `-3.4%` |
| `lidar dim=4` speed 0 | `6.53` | `6.31` | `-3.3%` |
| `rgbd dim=4` (`a=0 / a=ff`) speed 0 | `9.25 / 9.05` | `8.68 / 8.53` | `-6.1 / -5.9%` |
| `lidar dim=5` speed 0 | `8.01` | `7.39` | `-7.7%` |
| `pos+rgb dim=6` speed 0 | `10.92` | `10.13` | `-7.2%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` | `4.40 / 5.00 / 5.97 / 6.74` | `4.25 / 4.70 / 5.56 / 6.13` | `-3.3 / -6.0 / -6.9 / -9.0%` |
| `raw kdtree dim=4` (`32b`) `cl=6` | `5.13` | `4.96` | `-3.2%` |

Under Callgrind on Linux (toggled around `probe_decode_cloud` / `probe_*`),
`cg-rgbd-dec 0` (`cl=6` decode) drops `119,354,293 -> 117,290,448` Ir
(`-2.06M` Ir, `-1.7%`; `decode_internal` self `33.85M -> 31.34M`, `-7.4%`), and
`cg-rgbd-dec 5` (`cl=5` `decode_attributes`) drops `118,081,459 -> 116,288,239`
Ir (`-1.79M` Ir, `-1.5%`).

Verdict: **landed**.

## Fuse CornerTable Vertex Corners Into Non-Manifold Pass

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0, paired `B N N B` runs) and Ubuntu WSL
Callgrind (`Ir`). Safe Rust (`unsafe_code = "forbid"` in `draco-core`).
Measured over `63c9d9eb`.

In `CornerTable::init_inner` (`crates/draco-core/src/corner_table.rs`),
`break_non_manifold_edges` already swings left to each 1-ring fan's
`left_most_corner` (`first_c`) and walks the entire fan in corner order
`0..num_corners`, after which `compute_vertex_corners` allocated a second
`visited_corners` array and walked every 1-ring fan again. On clean manifold
meshes (`num_degenerated_faces == 0`, no broken non-manifold edges, no
non-manifold vertex fans), `break_non_manifold_edges` now populates
`self.vertex_corners[v] = first_c` during its pass and skips
`compute_vertex_corners`; if a degenerate face, non-manifold edge, or second
fan on any vertex is encountered, it clears `self.vertex_corners` and falls
back to `compute_vertex_corners`.

Paired `B N N B` Windows CPU-0 medians on the 69k-face Bunny mesh (mean of two
medians per binary). Encoded bytes are identical to `63c9d9eb` (FNV-1a) on all
56 `testdata` meshes at every speed `0..=10`, 616 encodes:

| Case | `63c9d9eb` (`enc ms`) | This commit (`enc ms`) | Change |
| --- | ---: | ---: | ---: |
| `bunny speed=0` | `29.90` | `28.30` | `-5.4%` |
| `bunny speed=4` | `13.70` | `12.55` | `-8.4%` |
| `bunny speed=5` | `12.10` | `10.64` | `-12.1%` |
| `bunny speed=8` | `9.09` | `7.47` | `-17.8%` |
| `bunny speed=10` (control, no `CornerTable`) | `2.05` | `2.06` | `+0.5%` |

Under Callgrind on Linux (`cg-bunny-enc 5`, toggled around `probe_encode_mesh`),
total instructions drop `161,663,363 -> 146,198,788` Ir (**`-15.46M` Ir,
`-9.6%`**). All of it is the second 1-ring traversal, inlined with
`CornerTable::init` into `MeshEncoder::encode_geometry_data`, where Callgrind
splits it by source file: `corner_table.rs` `28.93M -> 22.16M` (`-6.77M`), and
the standard-library helpers it inlines, `iter/range.rs` `-2.19M`,
`slice/index.rs` `-1.65M`, `num/uint_macros.rs` `-1.60M`, `cmp.rs` `-1.57M`,
plus `geometry_indices.rs` `-1.11M`. The second `visited_corners` array it
no longer clears is `-0.24M` of `memset`, and the last `-0.1M` is spread
thinner than the profile lists.

Verdict: **landed**.

## Face-Wise EdgeBreaker Seam Detection And Encoding

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0, paired `B N N B` runs) and Ubuntu WSL
Callgrind (`Ir`). Safe Rust (`unsafe_code = "forbid"` in `draco-core`).
Measured over `ed9f04e1`.

Two changes in `crates/draco-core/src/mesh_edgebreaker_encoder.rs`:

1. **Face-wise `EdgebreakerAttributeConnectivity::build`.** Walks
   `corner_table.opposite_corners.as_chunks::<3>()` face by face, reading point
   IDs directly from `mesh.faces().as_flattened()` via local-corner tables
   (`NEXT_LOCAL` / `PREV_LOCAL`) instead of calling `corner_table.face`,
   `next`/`previous`, and `mesh.face(c / 3)[c % 3]` on every corner, skipping
   `is_degenerated` when `num_degenerated_faces == 0` and comparing point IDs
   directly when `att.is_mapping_identity()`.
2. **Direct corner indexing and reused `visited_faces` in
   `encode_attribute_seams`.** Computes the three face corners from
   `face_idx * 3` without `corner_table.next`/`previous`, indexes
   `opposite_corners` and `seam_edges` directly (short-circuiting to `false`
   when `no_interior_seams`), and reuses one `visited_faces` buffer across
   attributes.

Under Callgrind on Linux (`cg-bunny-enc 5`, toggled around `probe_encode_mesh`),
total instructions drop `146,198,788 -> 137,278,141` Ir (**`-8.92M` Ir,
`-6.1%`**), with `corner_table.rs` `22.16M -> 19.22M`, `slice/index.rs`
`12.65M -> 9.84M`, and `uint_macros.rs` `8.46M -> 5.79M` Ir. On paired
`B N N B` Windows CPU-0 runs, `bunny speed=5` encode drops `10.67 -> 10.34 ms`
(`-3.1%`). Encoded bytes are identical to `ed9f04e1` (FNV-1a) on all 56
`testdata` meshes at every speed `0..=10`, 616 encodes.

Those meshes all decode with an explicit point map, so the identity-map branch
of `build` is never reached by them, and dropping the comparison at an edge's
second end changes none of their encodes. `attribute_seams_match_per_corner_navigation`
covers both: it checks `build` against per-corner navigation on grids with
either map, with and without a degenerate face, and requires each end
comparison to decide some edge.

Verdict: **landed**.

## Local 64-Bit Window In Tagged Symbol Decoding

2026-12-14, AMD Ryzen AI 7 350, Windows (`rustc 1.100.0`, release LTO, one
codegen unit, pinned to logical CPU 0, paired `B N N B` runs) and Ubuntu WSL
Callgrind (`Ir` / `--branch-sim=yes`). Safe Rust (`unsafe_code = "forbid"` in
`draco-core`). Measured over `e8bbf0f2`.

In `symbol_encoding::decode_tagged_symbols`
(`crates/draco-core/src/symbol_encoding.rs`), replaced per-symbol
`DecoderBuffer::decode_least_significant_bits32_fast` calls (which repeated
`nbits == 0` / `nbits > 32`, `bit_start_pos`, `bit_stream_end_pos.min(len)`,
and `(1u64 << len) - 1` mask calculation for every component) with a local
64-bit unaligned window over `in_buffer.remaining_data()` (`first_chunk::<8>()`
with tail fallback) and a per-chunk hoisted mask, advancing `in_buffer` once
at the end by `bit_offset.div_ceil(8)`.

Two local reader designs were compared under Callgrind `--branch-sim=yes` on
`cg-bunny-dec` (`bunny_cpp_standard.drc`, tagged symbols):

| Variant | `Ir` | `Bc` | `Bcm` |
| --- | ---: | ---: | ---: |
| `e8bbf0f2` (`DecoderBuffer::decode_least_significant_bits32_fast`) | `21,533,423` | `4,332,743` | `116,026` |
| 32-bit-refill `bit_buf` (`if bit_count < len`) | `20,363,031` (`-5.4%`) | `3,869,580` | `126,661` |
| **8-byte unaligned window (`first_chunk::<8>()`)** | `20,811,466` (`-3.4%`) | `3,845,067` | `81,232` |

The 32-bit-refill `bit_buf` (not kept on a branch; rejected on Callgrind `Bcm`
without a paired wall-clock run) cut more instructions (`-1.17M` Ir) but its
data-dependent `if bit_count < len` refill test mispredicts more than the code
it replaces (`+10,635` `Bcm` over `e8bbf0f2`, `+45,429` over the window). The
8-byte unaligned window has no such test: against `e8bbf0f2` it cuts `-0.72M`
Ir (`-3.4%`), `-0.49M` branches (`-11.3%`) and `-34,794` mispredictions
(`-30.0%`). On paired `B N N B` Windows CPU-0 runs across Bunny speeds
`0 / 4 / 5 / 8 / 10`, decode clock movement stays within `±1%` (`-0.5%`,
`-0.6%`, `-0.8%`, `+0.4%`, `-0.9%`), so the instruction reduction decides.

Verdict: **landed**.

## Adaptive Block Partition For KD-Tree Encoding

2026-12-15, AMD Ryzen AI 7 350 (Zen 5, Family `0x1a` Model `0x60`), Windows
(`rustc 1.100.0`, release LTO, one codegen unit, pinned to logical CPU 0,
alternating 6+6 paired `BCCBBCCBBCCB` runs), WSL Callgrind (`--branch-sim=yes`,
`--toggle-collect=*probe_encode_cloud*`), and AMD uProf 5.3.521
(`collect --config assess` Core PMCs + `timechart --event power -t 50`). Safe
Rust (`unsafe_code = "forbid"` in `draco-core`). Measured over `8f6eec60`.

Initial AMD uProf hardware profiling of `samply-rgbd` (80 encodes of a
200k-point RGBD cloud) showed **function-level** `PointDVector::partition()`
consuming **41.1% of CPU cycles** at `1.64` IPC with **12.90 branch
mispredictions per 1000 instructions** (`6.39%` of function branches
mispredicted) on `front_item[AXIS] >= value` / `back_item[AXIS] < value`.
Across the **whole `samply-rgbd` process**, baseline `8f6eec60` ran at `1.873`
IPC with `8.475` mispredicts PTI (`4.83%` of all process branches).

### Rejected variants (`probe/r129-rejected-partition-variants`, local branch tip `31a16190`)

1. **Unconditional inline block partition (`cb62aaa9` on probe branch):**
   `BLOCK = 32` gated only by `pts.len() >= 128` inside `partition_fixed_axis`.
   Added `+13.3–16.7M Ir` (`+7.0–8.5%`) across every cloud. Paid off on
   high-entropy `rgbd` (`-4.4–4.8%` speed 5/8) and `raw kdtree`
   (`-22.9–30.4%`), but regressed structured clouds where the scalar loop is
   already well predicted: `xyz dim=3` speed 5/8 `+5.09% / +4.13%` and
   `pos+rgb dim=6` speed 5/8 `+2.86% / +3.25%`.
2. **Inline first-block uniformity bailout (`31a16190` on probe branch):**
   checked `(raw_l <= 4 || raw_l >= 28) && (raw_r <= 4 || raw_r >= 28)` after
   the first left/right block pair and broke out to the scalar scan. Cut
   roughly half the instruction overhead on `xyz`/`rgb6` (`183.17M -> 176.82M`
   and `224.95M -> 218.82M`), but still added `+7.97M / +9.36M Ir` over
   `8f6eec60` because (a) nodes of size `128..512` still paid for the first
   64-point block pass, and (b) keeping the `[u8; 32]` stack buffers and
   `pts[lo..hi]` slice indexing inline inside `partition_fixed_axis` added
   `~4.2M Ir` across the `273k` small-node calls.

### Final adaptive design

Split `partition_fixed_axis<const DIM, const AXIS>` in
`crates/draco-core/src/dynamic_integer_points_kd_tree.rs` into:
- `partition_fixed_axis_scalar` (`#[inline(always)]`): the original
  `pts.iter_mut()` two-ended scan with zero block-buffer stack frame and no
  `pts[lo..hi]` re-slicing for `pts.len() < 128` (>95% of calls).
- `partition_fixed_axis_large` (`#[inline(never)]`, entered for
  `pts.len() >= 128`): branchlessly counts predicate transitions across the
  first and last 8 points (7 adjacent pairs per end, `14` transitions max; structured runs average
  `0..2`, random 50/50 data averages `7`). If `transitions < 4`, it dispatches
  directly to `partition_fixed_axis_scalar`; otherwise it runs the exact-order
  `BLOCK = 32` Edelkamp-Weiss block partition and finishes the `< 64` tail with
  `partition_fixed_axis_scalar`.

Byte-identical output verified on `66/66` cloud encodes (6 cloud types × all
speeds `0..=10`) against `8f6eec60`, `18/18` 200k-point FNV-1a hashes, and
`partition_fixed_dims_match_generic_two_ended_scan` (up to `len = 512`, red-
checked by reversing right-block swap order and observing immediate
`permutation mismatch` failure).

### Callgrind (`--branch-sim=yes`, 200k points, `probe_encode_cloud`)

| Case | `8f6eec60` (`Ir / Bc / Bcm`) | Rejected uncond (`cb62aaa9`) | Rejected bailout (`31a16190`) | Final adaptive (`Ir / Bc / Bcm`) | Final vs base (`Ir / Bcm`) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `cg-xyz 5` | `168.85M / 26.29M / 2,376,852` | `183.17M / 27.57M / 2,468,672` | `176.82M / 27.31M / 2,407,297` | `169.72M / 26.56M / 2,354,844` | `+0.52% / -0.93%` |
| `cg-xyz 8` | `172.59M / 25.79M / 2,145,315` | `186.91M / 27.07M / 2,244,192` | `180.56M / 26.82M / 2,175,989` | `173.46M / 26.07M / 2,123,506` | `+0.51% / -1.02%` |
| `cg-rgb6 5` | `209.45M / 32.72M / 2,595,742` | `224.95M / 34.13M / 2,671,026` | `218.82M / 33.88M / 2,656,373` | `210.77M / 33.04M / 2,638,061` | `+0.63% / +1.63%` |
| `cg-rgb6 8` | `214.32M / 32.03M / 2,363,898` | `229.82M / 33.44M / 2,440,753` | `223.68M / 33.19M / 2,426,237` | `215.64M / 32.35M / 2,406,200` | `+0.62% / +1.79%` |
| `cg-rgbd 5` | `236.60M / 38.04M / 3,761,828` | `253.28M / 38.89M / 3,159,008` | `252.65M / 39.92M / 3,212,806` | `244.02M / 38.79M / 3,222,362` | `+3.14% / -14.34%` |
| `cg-rgbd 8` | `241.83M / 36.88M / 3,325,392` | `258.51M / 37.73M / 2,722,646` | `257.87M / 38.76M / 2,776,076` | `249.25M / 37.63M / 2,791,378` | `+3.07% / -16.06%` |
| `cg-lidar 5` (dim=5) | `161.99M / 26.14M / 2,421,770` | `175.28M / 27.16M / 2,392,116` | `173.62M / 27.13M / 2,392,793` | `163.18M / 26.34M / 2,441,923` | `+0.73% / +0.83%` |
| `cg-lidar 8` (dim=5) | `164.19M / 25.60M / 2,236,466` | `177.47M / 26.63M / 2,216,290` | `175.81M / 26.59M / 2,217,766` | `165.37M / 25.80M / 2,266,457` | `+0.72% / +1.34%` |

### AMD uProf Core PMCs And Power (`samply-rgbd`, 80 × 200k encodes, final code)

| Metric (process-wide `samply-rgbd`) | `8f6eec60` | Final adaptive | Change |
| --- | ---: | ---: | ---: |
| `CYCLES_NOT_IN_HALT` (samples) | `12,264` | `11,328` | `-7.6%` |
| `IPC` | `1.873` | `2.002` | `+6.9%` |
| `RETIRED_BR_INST_MISP (PTI)` | `8.475` | `7.094` | `-16.3%` |
| `%RETIRED_BR_INST_MISP` | `4.83%` | `4.08%` | `-15.7%` |
| Package energy (3+3 alternating, 50 ms) | `33.66 J` (`28.91..34.72 J`) | `32.87 J` (`32.69..33.35 J`) | `-2.3%` (within turbo spread) |

### Paired 6+6 Windows CPU-0 Timings (`BCCBBCCBBCCB`, 200k points)

Decode served as the untouched control (`Dec ctrl`); all 18 FNV-1a hashes matched.

| Case (`200k` points) | `8f6eec60` med (`min..max`, ms) | Final adaptive med (`min..max`, ms) | Enc delta | Dec ctrl |
| --- | ---: | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `16.61 (16.55..18.68)` / `12.48 (12.40..12.62)` / `12.12 (12.09..12.23)` | `16.01 (15.97..16.06)` / `12.48 (12.39..12.54)` / `12.16 (12.11..12.18)` | `-3.58 / +0.00 / +0.33%` | `+0.31 / -0.08 / +1.62%` |
| `lidar dim=4` speed 0 / 5 / 8 | `16.28 (16.22..16.29)` / `12.21 (12.15..12.30)` / `12.01 (11.94..12.05)` | `15.93 (15.90..15.95)` / `12.36 (12.26..12.48)` / `12.18 (12.10..12.23)` | `-2.15 / +1.27 / +1.46%` | `-0.32 / +0.09 / +1.86%` |
| `rgbd dim=4` (`a=0`) speed 0 / 5 / 8 | `21.32 (21.28..21.41)` / `21.34 (21.28..21.42)` / `20.36 (20.31..20.43)` | `21.22 (21.18..21.31)` / `20.20 (20.13..20.24)` / `19.22 (19.15..19.32)` | `-0.47 / -5.34 / -5.58%` | `-1.24 / +0.17 / +0.65%` |
| `rgbd dim=4` (`a=ff`) speed 0 / 5 / 8 | `22.81 (22.74..22.84)` / `21.32 (21.29..21.41)` / `20.32 (20.28..20.36)` | `22.67 (22.61..22.83)` / `20.16 (20.13..20.21)` / `19.21 (19.10..19.28)` | `-0.61 / -5.44 / -5.46%` | `-1.01 / -0.52 / +0.12%` |
| `lidar dim=5` speed 0 / 5 / 8 | `17.80 (17.78..17.86)` / `14.27 (14.19..14.29)` / `13.98 (13.88..14.02)` | `17.49 (17.40..17.53)` / `14.24 (14.12..14.30)` / `13.94 (13.93..14.07)` | `-1.71 / -0.25 / -0.32%` | `+0.07 / -1.01 / -0.15%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `22.40 (22.33..22.57)` / `16.52 (16.44..16.62)` / `15.88 (15.82..16.03)` | `21.91 (21.85..22.01)` / `16.57 (16.49..16.62)` / `15.89 (15.85..15.97)` | `-2.19 / +0.30 / +0.09%` | `-0.77 / -0.39 / -0.46%` |
| `raw kdtree dim=3..6` (`14b`) `cl=6` | `16.86 / 18.37 / 19.17 / 19.94` | `12.18 / 13.69 / 14.50 / 15.59` | `-27.8 / -25.5 / -24.4 / -21.8%` | `+0.50 / +0.21 / -0.45 / -0.08%` |
| `raw kdtree dim=3..6` (`14b`) `cl=5` | `15.32 / 16.55 / 17.21 / 17.81` | `11.37 / 11.86 / 12.55 / 13.24` | `-25.8 / -28.3 / -27.1 / -25.7%` | `-3.36 / -0.45 / -0.37 / +0.35%` |
| `raw kdtree dim=3..6` (`14b`) `cl=2` | `15.20 / 16.54 / 17.13 / 17.78` | `11.33 / 11.86 / 12.56 / 13.23` | `-25.4 / -28.3 / -26.7 / -25.6%` | `-0.77 / +1.04 / +0.00 / +0.09%` |
| `raw kdtree dim=4` (`32b`) `cl=6 / 5 / 2` | `19.43 / 17.59 / 17.57` | `14.68 / 12.93 / 12.88` | `-24.5 / -26.5 / -26.7%` | `-0.31 / +0.97 / -0.11%` |

### The `lidar dim=4` Speed-5/8 Slowdown

The full matrix above showed `lidar dim=4` at `+1.27% / +1.46%`. The
Callgrind `cg-lidar` rows are the `dim=5` cloud, so the case was re-measured on
its own (`cg-lidar4`, `time-lidar4`), against `8f6eec60` (A), the final code
(B) and the final code with the block path disabled (`transitions < 100`, C):
the dispatch and the 8+8 probe stay, every large node takes the scalar scan.
C and the path counters below are on local branches
`probe/r129-lidar4-no-block-path` (`e6532bcf`) and
`probe/r129-lidar4-path-counters` (`b10b4e52`).

| `lidar dim=4` speed 5 | A | C | B |
| --- | ---: | ---: | ---: |
| Callgrind `Ir` | `136.43M` | `137.18M` (`+0.55%`) | `137.91M` (`+1.09%`) |
| Callgrind model `Bcm` | `2,033,155` | `2,032,035` | `2,018,049` (`-0.74%`) |

Half of the extra instructions is the dispatch itself (the `len >= 128` test
on all `166k` partition calls, the probe and the out-of-line call on the
`2,320` large ones); the other half is the block loop, about 6 instructions per
point on the points it takes. Path counters on the final code show how few
those are: `437` of `2,320` large nodes pass the probe, carrying `124k` of the
`2.3M` points large nodes hold, spread over all four axes (intensity `145`
nodes, the three position axes `40–144` each). Their predicate flips on
`15–50%` of adjacent pairs (`15–30%` for `316` of them), i.e. runs of 2–7
points, which the scalar scan already predicts in large part, so the
mispredicts the block loop removes (`14k` in the model) about pay for its
instructions and no more. The probe sorts correctly — the large nodes it keeps
on the scalar scan are sparser, `<30%` for all but `34` — the denser nodes are
simply few on this cloud.

Isolated clock (pinned to CPU 0, 40 encodes per process, order rotated,
decode of the same bitstream as the control):

| Run | Speed 5 B vs A | Speed 8 B vs A | Decode control |
| --- | ---: | ---: | ---: |
| A/B/C, 12 rounds | `-0.27%` (C `-0.22%`) | `-0.45%` (C `-0.16%`) | `+0.06..+0.27%` |
| A/B, 10 rounds | `+0.72%` (ranges disjoint) | `+0.17%` | `-0.05 / -0.22%` |

The same binaries in the full matrix (4+4) gave `+0.2% / +0.5%` for this case,
with per-case spreads of `2–3%` there (`xyz dim=3` came out `+1.8% / +2.8%` in
that run and `+0.42% / +0.07%` isolated). The effect on `lidar dim=4` is
therefore between zero and `+0.7%`, in line with the `+1.1%` instruction count
less the small mispredict saving; the `+1.3–1.5%` was the full matrix's
per-case noise. AMD uProf sampling (3 runs each) could not
resolve it: identical binaries varied `6%` in retired instructions.

Verdict: **landed**. Moving the block path out-of-line and gating it on an 8+8
transition probe eliminates the `+2.9–5.1%` speed-5/8 regressions on
`xyz dim=3` (`+0.00% / +0.33%`) and `pos+rgb dim=6` (`+0.30% / +0.09%`) while
strengthening `rgbd` (`-5.34%..-5.58%`) and preserving `-21.8%..-28.3%` on
`raw kdtree`. `lidar dim=4` at speed 5/8 costs `0..+0.7%`: half dispatch
overhead every large-node cloud pays, half a block loop applied to runs short
enough that the scalar scan predicts them. `lidar dim=4` speed 0 (`-2.15%`)
and `lidar dim=5` (`-1.71% / -0.25% / -0.32%`) improve.

## Hot-Path Rule Deduplication And 3-Component Dequantization

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit). Safe Rust (`unsafe_code = "forbid"` in `draco-core`). Measured
over `9f3be57b`.

Consolidated duplicated hot-path logic into single-source helpers, checked
in Callgrind: no case rose by more than `+0.08%` Ir (`cg-xyz 5`), table below:
- `ans::ReciprocalStep` shared by `RAnsBitEncoder` (`RabsStep`) and
  `RAnsSymbolEncoder` (`EncodeStep`).
- `corner_table::{NEXT_LOCAL, PREV_LOCAL}` shared with
  `mesh_edgebreaker_encoder`.
- `decoder_buffer::read_le_bits64` shared by
  `DecoderBuffer::decode_least_significant_bits32_fast` and
  `symbol_encoding::decode_tagged_symbols`.
- `DirectBitDecoder::peek_window_64` shared by
  `decode_least_significant_bits32` and `decode_rotated_bits_32`.
- `dynamic_integer_points_kd_tree`: named `LARGE_NODE` /
  `MIN_BLOCK_TRANSITIONS`, shared `leaf_widths` and `bit_is_constant`, and
  replaced unreachable `total_bits == 0` branches in `encode_leaf_fixed` /
  `decode_leaf_fixed` with `debug_assert!(total_bits > 0)`.
- `AttributeQuantizationTransform::inverse_transform_strided_u32`: generalized
  the 3-component deferred fast path from `num_components == 3 &&
  total_dimensionality == 3 && offset == 0` to any `num_components == 3` with
  a single 12-byte `extend_from_slice` per point.
- Kept separate (deliberately not unified to preserve layout/inlining):
  `encode_walk_fixed`/`decode_walk_fixed` vs generic walks (Round 122 showed
  layout sensitivity of ±5%) and the measured 3-component encoder path in
  `transform_strided_u32`.
- Not attempted in this round, so still duplicated: `best_axis_fixed` vs the
  `size >= 64` body of `get_and_encode_axis`; the half/number arithmetic of
  the fixed walks vs the generic ones; the write strategies of
  `inverse_transform_strided_u32` vs `inverse_transform_attribute`; the
  quantization loop of `transform_strided_u32` vs `transform_attribute` and
  the three per-point packers in `KdTreeAttributesEncoder`; the hand-written
  `next_axis` step in `DirectBitDecoder::decode_rotated_bits_32`.

Paired 4+4 Windows CPU-0 medians (`9f3be57b` vs `9ef3241f`, alternating
`BCCBBCCB`, 18/18 FNV-1a hashes identical; `raw kdtree` decode has no float
attributes and serves as the untouched control at `-1.3%..+1.0%`):

| Case (`200k` points) | `9f3be57b` dec med (`min..max`, ms) | `9ef3241f` dec med (`min..max`, ms) | Dec delta | Enc delta |
| --- | ---: | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `6.36 (6.33..6.37)` / `6.33 (6.29..6.43)` / `6.13 (6.06..6.22)` | `6.07 (6.06..6.11)` / `6.13 (6.11..6.16)` / `5.84 (5.78..6.07)` | **`-4.56 / -3.08 / -4.81%`** | `-1.32 / -0.04 / -0.29%` |
| `lidar dim=4` speed 0 / 5 / 8 | `6.24 (6.22..6.30)` / `5.38 (5.32..5.43)` / `5.18 (5.14..5.28)` | `5.94 (5.89..5.96)` / `5.12 (5.03..5.16)` / `4.95 (4.90..5.05)` | **`-4.89 / -4.65 / -4.54%`** | `-1.53 / -0.85 / -1.40%` |
| `rgbd dim=4 (a=0)` speed 0 / 5 / 8 | `8.38 (8.33..8.39)` / `8.70 (8.60..8.78)` / `8.48 (8.37..8.49)` | `7.99 (7.92..8.08)` / `8.39 (8.28..8.51)` / `7.92 (7.84..8.00)` | **`-4.65 / -3.45 / -6.55%`** | `-0.98 / -1.08 / -0.78%` |
| `rgbd dim=4 (a=ff)` speed 0 / 5 / 8 | `8.42 (8.33..8.52)` / `8.78 (8.63..8.79)` / `8.55 (8.36..8.58)` | `8.04 (7.97..8.12)` / `8.39 (8.35..8.50)` / `7.87 (7.73..7.95)` | **`-4.57 / -4.50 / -8.07%`** | `-0.28 / -1.26 / -0.57%` |
| `lidar dim=5` speed 0 / 5 / 8 | `7.33 (7.31..7.35)` / `6.93 (6.93..6.98)` / `6.78 (6.69..6.82)` | `7.05 (6.99..7.16)` / `6.67 (6.60..6.73)` / `6.47 (6.38..6.54)` | **`-3.82 / -3.82 / -4.43%`** | `-0.43 / +0.04 / +0.25%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `9.67 (9.64..9.70)` / `9.19 (9.06..9.33)` / `8.82 (8.64..8.89)` | `9.63 (9.60..9.73)` / `8.96 (8.90..9.02)` / `8.58 (8.45..8.65)` | `-0.36 / -2.50 / -2.67%` | `-0.94 / -1.18 / -0.79%` |
| `raw kdtree` dec ctrl (`cl=5 dim=3..6`) | `3.92 / 4.43 / 5.28 / 5.71` | `3.87 / 4.40 / 5.21 / 5.75` | `-1.28 / -0.68 / -1.14 / +0.70%` | — |

| Case | `9f3be57b` (`Ir / Bc / Bcm`) | After Round 130 (`Ir / Bc / Bcm`) | Ir delta |
| --- | ---: | ---: | ---: |
| `cg-rgbd 5` | `244.02M / 38.79M / 3,022,706` | `243.18M / 38.78M / 3,041,006` | `-0.35%` |
| `cg-rgbd-dec 5` | `115.31M / 12.93M / 993,995` | `108.32M / 11.92M / 1,034,378` | **`-6.07%`** (`-7.00M Ir`) |
| `cg-xyz 5` | `169.72M / 26.56M / 2,155,138` | `169.85M / 26.56M / 2,175,468` | `+0.08%` |
| `cg-rgb6 5` | `210.77M / 33.04M / 2,437,865` | `210.82M / 32.95M / 2,375,099` | `+0.02%` (`-62.8k Bcm`) |
| `cg-bunny-enc 5` | `136.66M / 30.55M / 874,584` | `136.66M / 30.55M / 874,519` | `+0.00%` |
| `cg-bunny-dec 5` | `20.81M / 3.85M / 81,210` | `20.81M / 3.85M / 81,209` | `0.00%` |

Verdict: **landed**.

## Bit-Coder Reserve Sizing And Seam Order Hoist

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit). Safe Rust (`unsafe_code = "forbid"` in `draco-core`). Measured
over `9ef3241f`.

Memory-footprint reductions without breaking public semver:
- `RAnsBitEncoder::end_encoding`: replaced raw `bits.len() * 4 + 8` reservation
  with a binary-entropy estimate from `zero_prob` (`-(p0*log2(p0) + p1*log2(p1))`
  bits/symbol + 16 B) and reused an internal `ans_scratch: Vec<u8>` across
  calls. For 10M bits at `zero_prob = 255` the reservation drops from
  `1.19 MiB` to `45.0 KiB` (an estimate, not a bound: a stream that codes
  larger grows the buffer).
- `DirectBitDecoder::end_decoding`: clears and shrinks `self.bits` immediately
  on stream end instead of retaining the copied `Vec<u32>` until the decoder is
  dropped. (Borrowing `&'a [u8]` directly would change the public
  `DirectBitDecoder` type signature, so it is deferred to a major release.)
- `MeshEdgebreakerEncoder::encode_attribute_seams`: hoisted
  `connectivity_corner_order()` out of the `for attr_conn` loop so multi-
  attribute meshes build the corner-order vector once instead of once per
  non-position attribute.

Callgrind across all 6 probes stayed neutral (`+0.00%..+0.06% Ir`):
`cg-rgbd 5` `243.18M -> 243.33M`, `cg-rgbd-dec 5` `108.32M -> 108.39M`,
`cg-xyz 5` `169.85M -> 169.92M`, `cg-rgb6 5` `210.82M -> 210.86M`,
`cg-bunny-enc 5` `136.66M -> 136.67M`, `cg-bunny-dec 5` `20.81M -> 20.81M`.

Follow-up allocation audit under `std::alloc::System` (counting `GlobalAlloc`)
caught that keeping `ans_scratch` inside each `RAnsBitEncoder` instance did not
reuse buffers across `FoldedBit32Encoder`'s 32 separate plane encoders and
raised `rgbd 200k enc` peak live bytes by `+143 KiB` (`5,890,264 -> 6,036,406 B`).
Passing a single shared `scratch: &mut Vec<u8>` via
`end_encoding_with_scratch` in `FoldedBit32Encoder::end_encoding` (with
`1.05x + 32 B` entropy headroom) fixed the peak and dropped 32 allocations per
encode:

| Scenario (`std::alloc::System`) | `9ef3241f` (before) | `b6c6fb90` (per-instance scratch) | Shared `FoldedBit32` scratch |
| --- | ---: | ---: | ---: |
| `rans 10M zeros end_encoding` | `3 calls / 1,257,118 B alloc / 7,102 B live` | `3 calls / 53,220 B / 53,212 B live` | **`3 calls / 55,540 B (-95.6%) / 7,102 B live`** |
| `direct_bit_dec after end_dec` | `1 call / 1,000,004 B live` | `0 B live` | **`0 B live`** |
| `rgbd 200k enc (speed 5)` | `189 calls / 8,346,503 B / 5,890,264 B peak` | `190 calls / 8,399,100 B / 6,036,406 B peak` | **`157 calls (-32) / 8,268,434 B (-76 KiB) / 5,890,264 B peak`** |
| `grid 100x100 (3 attrs) enc` | `142 calls / 4,369,160 B` | `141 calls / 4,283,751 B` | **`141 calls / 4,283,813 B (-83.3 KiB)`** |

Verdict: **landed**.

## Bitmask Block Partition, Direct Fixed Partition Call, And Branchless Half Delta

2026-12-15, WSL Callgrind (`--branch-sim=yes`) and Windows CPU-0 paired 3+3
(`BCCBBC`) runs (`rustc 1.100.0`, release LTO, one codegen unit). Safe Rust
(`unsafe_code = "forbid"` in `draco-core`). Measured over `b6c6fb90`.

Callgrind function breakdown of `cg-rgbd 5` on `b6c6fb90` showed
`PointDVector::partition` accounting for **36.0% of total instructions
(`87.61M Ir`)**, **51.3% of branch mispredicts (`1.56M Bcm`)**, and **99.99% of
indirect-branch mispredicts (`439.6k Bim` out of `897.5k Bi`)**:
- `partition_fixed_axis_large` (nodes `>= 128`, all 4 axes): `~36M Ir` (~41% of
  `partition`), with `partition_fixed_axis_large::<4, 3>` alone at `25.69M Ir`.
- Small nodes (`< 128`) + double dimension/axis dispatch in `PointDVector::partition`:
  `~51.6M Ir` (~59% of `partition`).

Three targeted changes in `crates/draco-core/src/dynamic_integer_points_kd_tree.rs`:
1. Replaced `[u8; 32]` stack offset buffers in `partition_fixed_axis_large`
   with register-resident `u32` bitmasks (`mask_l` / `mask_r`) iterated via
   `trailing_zeros()` and `mask &= mask - 1`, preserving exact left-to-right /
   right-to-left swap pairing.
2. Called `partition_fixed::<DIM>` directly from `encode_walk_fixed` instead of
   re-dispatching through `PointDVector::partition` on `self.dimension`.
3. Replaced the `if left { ... } else { ... }` branch in `encode_walk_fixed`
   with `num_remaining_points / 2 - first_half.min(second_half)`.

| Case | `b6c6fb90` (`Ir / Bc / Bcm / Bi`) | After Round 132 (`Ir / Bc / Bcm / Bi`) | Ir delta |
| --- | ---: | ---: | ---: |
| `cg-rgbd 5` | `243.33M / 38.93M / 3,044,841 / 898k` | `225.79M / 35.49M / 2,957,207 / 449k` | **`-7.21%`** (`-17.54M Ir`) |
| `cg-xyz 5` | `169.92M / 26.62M / 2,175,580 / 273k` | `156.42M / 25.98M / 2,312,075 / 458` | **`-7.94%`** (`-13.50M Ir`) |
| `cg-rgb6 5` | `210.86M / 32.97M / 2,377,073 / 633k` | `196.33M / 32.02M / 2,369,532 / 317k` | **`-6.89%`** (`-14.52M Ir`) |

Paired 4+4 Windows CPU-0 medians (`b6c6fb90` vs `839cc836`, alternating
`BCCBBCCB`, 18/18 FNV-1a hashes identical; untouched `Dec` control stayed within
`-0.76%..+0.93%` across all 18 point clouds):

| Case (`200k` points) | `b6c6fb90` enc med (`min..max`, ms) | `839cc836` enc med (`min..max`, ms) | Enc delta | Dec ctrl |
| --- | ---: | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `16.22 (16.17..16.26)` / `12.66 (12.63..12.73)` / `12.33 (12.28..12.37)` | `15.79 (15.77..15.84)` / `12.29 (12.26..12.39)` / `11.93 (11.89..11.97)` | **`-2.62 / -2.88 / -3.24%`** | `+0.08 / +0.89 / +0.69%` |
| `lidar dim=4` speed 0 / 5 / 8 | `15.93 (15.89..15.95)` / `12.27 (12.20..12.34)` / `12.07 (12.01..12.14)` | `15.89 (15.77..15.95)` / `12.21 (12.17..12.27)` / `12.02 (11.91..12.08)` | `-0.25 / -0.53 / -0.46%` | `+0.93 / -0.29 / +0.40%` |
| `rgbd dim=4 (a=0)` speed 0 / 5 / 8 | `21.05 (21.04..21.10)` / `19.87 (19.83..19.99)` / `19.06 (18.89..19.08)` | `21.19 (21.14..21.23)` / `19.72 (19.66..19.81)` / `18.66 (18.50..18.67)` | `+0.67 / -0.73 / -2.12%` | `+0.19 / +0.23 / -0.50%` |
| `rgbd dim=4 (a=ff)` speed 0 / 5 / 8 | `22.63 (22.54..22.73)` / `19.81 (19.72..19.93)` / `19.10 (18.92..19.13)` | `22.70 (22.49..22.75)` / `19.66 (19.64..19.70)` / `18.64 (18.49..18.66)` | `+0.31 / -0.78 / -2.38%` | `+0.44 / -0.53 / +0.06%` |
| `lidar dim=5` speed 0 / 5 / 8 | `17.40 (17.30..17.50)` / `14.21 (14.19..14.30)` / `13.84 (13.83..13.94)` | `16.98 (16.91..17.06)` / `13.92 (13.87..14.00)` / `13.52 (13.47..13.61)` | **`-2.39 / -2.04 / -2.35%`** | `-0.49 / -0.44 / -0.54%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `21.79 (21.67..21.82)` / `16.31 (16.23..16.36)` / `15.75 (15.69..15.77)` | `21.30 (21.21..21.38)` / `15.77 (15.72..15.81)` / `15.05 (14.98..15.17)` | **`-2.25 / -3.31 / -4.38%`** | `-0.76 / +0.06 / -0.59%` |
| `raw kdtree` (`14b`) `cl=6 / 5 / 2` | `12.38..15.42` / `11.61..13.06` / `11.43..13.01` | `11.86..14.90` / `11.02..12.55` / `10.94..12.39` | **`-1.2..-4.2%` / `-2.5..-5.0%` / `-3.0..-4.7%`** | `-1.15..+2.77%` |

Verdict: **landed**.

## Branchless DirectBitEncoder::encode_bit And 64-Bit EdgeBreaker Symbol Window

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit). Safe Rust (`unsafe_code = "forbid"` in `draco-core`). Measured
over `839cc836`.

Tested three remaining bit-coder / EdgeBreaker speed ideas:
1. **Landed — branchless `DirectBitEncoder::encode_bit`:** replaced
   `if bit { self.local_bits |= 1u64 << (63 - self.num_local_bits); }` with
   `self.local_bits |= u64::from(bit) << (63 - self.num_local_bits);`.
   - `cg-rgbd 5`: `225.79M -> 223.71M Ir` (`-2.08M Ir` / `-0.92%`),
     `Bcm` `2,957,207 -> 2,826,458` (`-130,749` / `-4.4%`).
   - `cg-xyz 5`: `Bcm` `2,312,075 -> 2,097,047` (`-215,028` / `-9.3%`),
     `Bc` `-255.7k`, but `Ir` `156.42M -> 156.98M` (`+0.55M` / `+0.35%`).
   - `cg-rgb6 5`: `Bcm` `2,369,532 -> 2,268,528` (`-101,004` / `-4.3%`),
     `Bc` `-308.8k`, but `Ir` `196.33M -> 197.96M` (`+1.63M` / `+0.83%`).
   - Verified on paired 4+4 Windows CPU-0 runs (`839cc836` vs `407a0d8b`,
     alternating `BCCBBCCB`, 18/18 FNV-1a hashes identical, untouched cloud
     `Dec` control within `-0.75%..+0.32%` on speed 0/5 `xyz`/`rgbd`/`lidar4`):
     despite the small `+0.35% / +0.83% Ir`, eliminating `101k–215k` branch
     mispredictions is faster on every cloud at speed 5, `xyz` and `pos+rgb`
     included. `xyz` speed 0 (`-0.60%`) and `pos+rgb` speed 8 (`-0.86%`) sit
     inside or at the edge of the control's spread, and the control covers
     speeds 0 and 5 only:
     - `xyz dim=3` speed 0 / 5 / 8: `-0.60%` (`15.82 -> 15.73 ms`), **`-1.54%`** (`12.31 [12.29..12.32] -> 12.12 [12.08..12.12] ms`), `-1.05%` (`11.92 -> 11.79 ms`).
     - `pos+rgb dim=6` speed 0 / 5 / 8: **`-2.52%`** (`21.42 [21.34..21.50] -> 20.88 [20.82..20.93] ms`), **`-2.36%`** (`15.89 [15.88..15.92] -> 15.52 [15.47..15.57] ms`), `-0.86%` (`15.08 -> 14.95 ms`).
     - `lidar dim=4` speed 0 / 5 / 8: **`-2.95% / -3.94% / -2.63%`**; `rgbd dim=4` (`a=0 / a=ff`) speed 5: **`-2.52% / -2.69%`**, speed 8: **`-1.53% / -1.67%`**; `lidar dim=5` speed 0 / 5: `-1.61% / -1.64%`; `raw kdtree`: `-0.8%..-1.8%`.
2. **Landed — 64-bit window in `MeshEdgebreakerDecoder::decode_symbol_stream`:**
   added `DecoderBuffer::bit_stream_slice()` and replaced per-symbol
   `decode_least_significant_bits32(1)` / `(2)` calls with a local 64-bit
   window reading `raw & 1` / `raw & 7` directly for standard-traversal
   EdgeBreaker bitstreams. `cg-bunny-dec` cannot see this: its
   `bunny_cpp_standard.drc` is a sequential mesh (method 0), and its Ir is
   identical to the instruction with and without the change. Measured
   instead with a file-decode probe (`probe_decode_mesh` on a whole file,
   this commit with only `mesh_edgebreaker_decoder.rs` taken from `839cc836`
   as the base): `lamp_cpp_std.drc` `27.98M -> 27.90M Ir` (`-80.4k`,
   `-0.29%`), `bunny_gltf.drc` `124.90M -> 124.45M Ir` (`-453k`, `-0.36%`),
   `Bcm` within `+3`/`+76` of base; `bunny_cpp.drc` (valence traversal, which
   reads symbols elsewhere) is unchanged. Small, but on the instruction count
   only, with no clock run.
3. **Rejected — symmetric per-corner seam marking in
   `EdgebreakerAttributeConnectivity::build`:** removing `if opp_idx < c_idx`
   and evaluating both sides of every interior edge saved `-36.8k Bcm` on
   `cg-bunny-enc 5` (`874.6k -> 837.7k`) at a cost of `+3.96M Ir` (`136.67M ->
   140.63M`, `+2.9%`) and `+624k Bc`. Reverted.

Verdict: **landed** (items 1–2 kept, item 3 rejected).

## KD-Tree Node-Size Histogram, Single-Pass Mask/Bits Scan, And Rejected Partition Variants

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit) and Windows CPU-0 (`rustc 1.100.0`). Safe Rust
(`unsafe_code = "forbid"` in `draco-core`). Measured over `a5d89a39`.

### Diagnostics: node-size histogram and `dim = 8` vs `dim = 6`

Exact deterministic `partition_fixed` call and element counts on 200k-point
clouds:

| Node size bucket | `rgbd4_aff` speed 5 (`calls% / elems%`) | `xyz3` speed 5 (`calls% / elems%`) | `rgb6` speed 5 (`calls% / elems%`) | `rgbd4_aff` speed 0 (`calls% / elems%`) |
| --- | ---: | ---: | ---: | ---: |
| `3..7` | `71.0% / 18.4%` | `74.8% / 18.1%` | `81.9% / 22.7%` | `86.0% / 25.2%` |
| `8..15` | `17.1% / 11.3%` | `14.9% / 9.1%` | `11.0% / 7.9%` | `8.0% / 6.4%` |
| `16..31` | `7.0% / 9.2%` | `5.7% / 7.2%` | `3.8% / 5.6%` | `3.4% / 5.6%` |
| `32..63` | `3.0% / 8.7%` | `2.5% / 6.4%` | `1.6% / 4.9%` | `1.1% / 3.9%` |
| `64..127` | `0.9% / 5.0%` | `1.1% / 5.9%` | `0.8% / 5.2%` | `0.7% / 5.1%` |
| `128..255` | `0.4% / 4.7%` | `0.5% / 5.7%` | `0.4% / 5.6%` | `0.4% / 4.8%` |
| `256..1023` | `0.5% / 20.3%` | `0.4% / 10.5%` | `0.3% / 10.6%` | `0.3% / 9.5%` |
| `1024+` | `0.1% / 22.5%` | `0.1% / 37.0%` | `0.1% / 37.5%` | `0.1% / 39.6%` |

Raw 200k-point KD-tree (`14b`) `dim = 3..=8` medians on Windows:
- `cl=6`: `dim=6` `15.26 ms` enc / `6.48 ms` dec → `dim=7` `28.89 ms` (+89%) / `8.22 ms`, `dim=8` `30.88 ms` (+102%) / `8.82 ms`.
- `cl=5`: `dim=6` `12.69 ms` enc / `6.10 ms` dec → `dim=7` `23.08 ms` (+82%) / `7.58 ms`, `dim=8` `23.66 ms` (+86%) / `7.97 ms`.
Decode scales nearly linearly with dimension (`+31%` for `8/6`), while encode
jumps `~1.9x` above `dim = 6` because `dim > 6` falls back to the generic walk
and scalar partition.

### Ideas tested

| Variant | `rgbd0` (`Ir / Bcm`) | `rgbd5` (`Ir / Bcm`) | `xyz5` (`Ir / Bcm`) | `rgb6_5` (`Ir / Bcm`) | Verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| Base `a5d89a39` | `308.48M / 2,287,808` | `223.56M / 2,833,800` | `156.91M / 2,108,228` | `197.93M / 2,246,098` | baseline |
| **Landed — single-pass `encode_points_auto_bits`** | `308.13M / 2,291,798` (`-354k`) | `223.26M / 2,812,685` (`-297k`) | `157.05M / 2,091,224` (`+140k`, `-17k Bcm`) | `197.16M / 2,255,005` (`-764k`) | **landed** |
| Rejected — `best_axis_fixed` `known_split` skip | `307.45M / 2,297,013` (`-1.03M`) | `224.39M / 2,834,906` (`+837k`) | `157.02M / 2,099,143` (`+198k Bc`) | `198.02M / 2,244,361` (`+168k Bc`) | rejected (`cl=5` overhead) |
| Rejected — `LARGE_NODE = 64` | `308.68M / 2,255,175` (`+551k`) | `224.07M / 2,771,138` (`+813k`) | `157.41M / 2,093,931` (`+361k`) | `197.54M / 2,254,554` (`+374k`) | rejected (`+Ir` from 16-pt probe on 64–127) |
| Rejected — branchless 2-pass `16..127` | `314.71M / 2,126,311` (`+6.59M`) | `227.78M / 2,694,891` (`+4.52M`) | `163.91M / 2,097,116` (`+6.86M`) | `203.90M / 2,178,303` (`+6.74M`) | rejected (`+3.4–4.4% Ir` on structured clouds) |

The single pass rests on Callgrind alone: no clock run backs it, and on `xyz` it
costs `+140k Ir` for `17k` fewer mispredicts.

Fusing child counts into the parent partition scan (idea 6) was not built: the
histogram shows `>= 64` nodes at `cl=6` are only `0.8–1.2%` of calls (`~2.6k–4.2k`
nodes) and `cl <= 5` never counts axes.

Verdict: **landed** (single-pass `encode_points_auto_bits` kept; `known_split`,
`LARGE_NODE = 64`, and 2-pass `16..127` partition rejected).

## MSB-First rANS Bit Encoder, 2-Way Lockstep FoldedBit32, And Precomputed KD-Tree Leaf Decode

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit) and Windows CPU-0 (`rustc 1.100.0`). Safe Rust
(`unsafe_code = "forbid"` in `draco-core`). Measured over `4ca59bf7`.

### Changes landed

1. **MSB-first `RAnsBitEncoder` + `u32::reverse_bits()`:** replaced the
   LSB-first `u32` accumulator and per-bit `one_count` field in
   `RAnsBitEncoder` (`crates/draco-core/src/rans_bit_encoder.rs`) with an
   MSB-first `u64` accumulator (`local_bits = (local_bits << 1) | bit`).
   `encode_least_significant_bits32` no longer reverses bits, `one_count` is
   summed via `count_ones()` once in `prepare_encoding` instead of on every
   bit, and `bit_utils::reverse_bits32` delegates to `u32::reverse_bits`.
   Measured alone (`4B1`): `cg-rgbd 5` `-5.47M Ir` (`-2.45%`), `cg-xyz 5`
   `-3.16M Ir` (`-2.01%`), `cg-rgb6 5` `-3.50M Ir` (`-1.78%`).
2. **2-way lockstep `FoldedBit32Encoder::end_encoding`:** added
   `RAnsBitEncoder::end_encoding_pair_with_scratch` so `FoldedBit32Encoder`
   encodes consecutive pairs of independent bit-plane streams in lockstep,
   overlapping two serial `RabsStep::write` dependency chains on out-of-order
   ALUs before emitting both streams in exact `(a, b)` order. Under
   `std::alloc::System`, `rgbd 200k enc` increases by `+1` allocation
   (`157 -> 158`) and `+33 KiB` transient scratch with identical peak
   (`5,890,264 B`) and live (`1,391,948 B`) bytes.
3. **Branchless precomputed leaf decode (`DirectBitDecoder::decode_leaf_rotated_32`):**
   precomputes `(shifts, masks)` once per leaf without `if nb != 0` branches
   (`top -= nb; shifts[j] = top & 63; masks[j] = ((1u64 << nb) - 1) as u32`)
   and keeps `(pos, num_used_bits)` in local variables across the leaf's points.
   On `cg-rgbd-dec 5`, branchless `decode_rotated_bits_32` alone cut `-1.10M Ir`
   and `-590k Bc` (`108.32M -> 107.22M`), while precomputed shifts/masks +
   local cursor cut `-5.27M Ir` (`108.32M -> 103.04M`, `-4.87%`) and `-590k Bc`.
4. **Crate-internal checked-width helper (`DirectBitEncoder::encode_bits_valid_width`):**
   preserves `assert!(nbits > 0 && nbits <= 32)` on all public
   `encode_least_significant_bits32` APIs while letting `encode_leaf_fixed`
   (which already guards `nb != 0` and `bit_length <= 32`) call a
   `debug_assert!`-guarded internal helper. Cuts `cg-rgb6 5` by `-2.07M Ir` and
   `-841k Bc` (`194.50M -> 192.43M`).

### Diagnostics and rejected variants

- **`rabs_desc_read_p1` branchless codegen (verified via `objdump -d`):**
  LLVM already emits branchless `cmp` + `cmovae` + `setb` + `lea` in
  `DynamicIntegerPointsKdTreeDecoder::decode_number` and elides the slice
  bounds check in `read_normalize`. No change needed.
- **4-way lockstep `FoldedBit32Encoder::end_encoding` (rejected):** paired 4+4
  Windows CPU-0 clocks (`2-way` vs `4-way`) showed 4-way is slower on every
  `cl=5/6` cloud by `+1.0%` to `+3.1%` (`rgbd speed 5` `+3.13% / +2.82%`,
  `lidar5` `+2.28%`, `pos+rgb` `+1.89%`) due to register spilling across four
  concurrent `AnsCoder` states. Reverted to 2-way.
- **`#[inline]` A/B on bit coders (diagnostic):** removing `#[inline]` from
  `DirectBitEncoder`, `DirectBitDecoder`, `FoldedBit32*`, and `RAnsBitEncoder`
  left encode Callgrind Ir identical (intra-crate inlining) but regressed
  `cg-rgbd-dec 5` by `+4.41M Ir` (`103.04M -> 107.45M`, `+4.28%`) because
  `decode_leaf_rotated_32` stopped inlining into `decode_leaf_fixed`. Kept
  `#[inline]`.

### Callgrind (`--branch-sim=yes`, 200k points / Bunny, `4ca59bf7` → final)

| Case | `4ca59bf7` (`Ir / Bc / Bcm`) | Final (`Ir / Bc / Bcm`) | Delta (`Ir`) |
| --- | ---: | ---: | ---: |
| `cg-rgbd 5` | `223.26M / 35.84M / 2,812,685` | `219.00M / 34.29M / 2,804,258` | `-4.26M (-1.91%)` |
| `cg-rgbd-dec 5` | `108.39M / 11.99M / 1,034,369` | `103.04M / 11.33M / 1,070,289` | `-5.35M (-4.93%)` |
| `cg-xyz 5` | `157.05M / 26.27M / 2,091,224` | `154.56M / 25.25M / 2,086,532` | `-2.49M (-1.59%)` |
| `cg-rgb6 5` | `197.16M / 32.63M / 2,255,005` | `192.43M / 30.47M / 2,253,866` | `-4.73M (-2.40%)` |
| `cg-bunny-enc 5` (ctrl) | `135.27M / 30.30M / 874,566` | `135.27M / 30.30M / 874,532` | `0.00%` |
| `cg-bunny-dec 5` (ctrl) | `20.81M / 3.85M / 81,194` | `20.81M / 3.85M / 81,212` | `0.00%` |

### Paired 4+4 Windows CPU-0 Timings (`BCCBBCCB`, `4ca59bf7` → final)

All 18/18 FNV-1a hashes matched; `bunny speed=10` served as the untouched
control (`+0.00%` enc / `+0.00%` dec).

| Case (`200k` points) | Enc base → cand (ms) | Enc % | Dec base → cand (ms) | Dec % |
| --- | ---: | ---: | ---: | ---: |
| `xyz dim=3` speed 0 / 5 / 8 | `15.57→15.29` / `12.17→11.66` / `11.92→11.39` | `-1.83 / -4.19 / -4.40%` | `6.05→6.03` / `6.06→6.12` / `6.02→5.97` | `-0.41 / +0.99 / -0.75%` |
| `lidar dim=4` speed 0 / 5 / 8 | `15.30→15.23` / `11.73→11.66` / `11.59→11.45` | `-0.52 / -0.64 / -1.17%` | `5.88→5.62` / `5.17→4.84` / `5.03→4.75` | `-4.59 / -6.29 / -5.47%` |
| `rgbd dim=4` (`a=0`) speed 0 / 5 / 8 | `20.31→20.23` / `18.97→18.34` / `18.19→17.54` | `-0.44 / -3.32 / -3.57%` | `7.97→7.95` / `8.55→8.52` / `8.29→8.43` | `-0.31 / -0.35 / +1.69%` |
| `rgbd dim=4` (`a=ff`) speed 0 / 5 / 8 | `21.89→21.74` / `18.94→18.43` / `18.19→17.55` | `-0.69 / -2.67 / -3.52%` | `7.99→7.97` / `8.61→8.50` / `8.31→8.37` | `-0.25 / -1.16 / +0.72%` |
| `lidar dim=5` speed 0 / 5 / 8 | `16.71→16.69` / `13.65→13.51` / `13.52→13.20` | `-0.18 / -1.03 / -2.33%` | `7.15→6.78` / `6.75→6.62` / `6.50→6.42` | `-5.24 / -1.85 / -1.15%` |
| `pos+rgb dim=6` speed 0 / 5 / 8 | `20.86→20.34` / `15.64→14.97` / `15.09→14.45` | `-2.52 / -4.22 / -4.21%` | `9.62→9.20` / `8.88→8.82` / `8.59→8.56` | `-4.42 / -0.62 / -0.23%` |
| `raw kdtree` `cl=6` `dim=3..6` | `11.80..14.83 → 11.64..14.38` | `-0.33..-3.07%` | `4.04..6.12 → 3.93..5.96` | `-0.09..-2.72%` |
| `raw kdtree` `cl=5` `dim=3..6` | `10.99..12.48 → 10.79..12.02` | `-0.73..-3.65%` | `3.90..5.79 → 3.82..5.76` | `-0.10..-2.14%` |
| `raw kdtree` `cl=2` `dim=3..6` | `11.04..12.43 → 10.70..12.00` | `-1.28..-3.46%` | `3.94..5.71 → 3.65..5.64` | `-0.29..-7.36%` |
| `bunny` speed `0 / 4 / 5 / 8 / 10` | `26.93..2.01 → 26.53..2.01` | `-1.49..-2.20% / +0.00%` | `10.24..1.12 → 10.11..1.12` | `-4.31..+0.00%` |

Bunny decode, which this round does not touch, moved by up to `-4.31%`, so the
run does not establish a single-case delta below about 4% on its own; the
consistent sign across clouds and speeds is what carries the encode result.
`rgbd` speed 8 decode went the other way (`+0.72% / +1.69%`) on a path this
round does change, and was not investigated.

Verdict: **landed**.

### Follow-up: rgbd decode at speeds 5 and 8 (task 893)

2026-12-16, `4ca59bf7` against `f7123327` alone, through one small bench
(`200k`-point rgbd cloud, one speed, decode or encode only, identical streams
on both sides), six rounds with the order rotated.

| | Linux (WSL, `perf stat`) | Windows (CPU 0, whole run) |
| --- | ---: | ---: |
| decode `a=ff` speed 8 | `-7.3%` cycles, `-5.0%` instructions | `+3.0%` |
| decode `a=0` speed 8 | `-7.6%`, `-5.0%` | `+2.4%` |
| decode `a=ff` speed 5 | `-4.9%`, `-4.8%` | `+1.8%` |
| decode `a=ff` speed 0 | `-4.5%`, `-4.0%` | `-0.6%` |
| encode `a=ff` speed 8 | `-5.6%` | `-3.6%` |

The pairs agree within a cell on both systems, so both columns are real: the
same rustc, the same source, faster on Linux and `2-3%` slower on Windows at
speeds 5 and 8. Building both with `-C llvm-args=-align-loops=64` leaves the
Windows figures where they were (`+2.2..+3.2%` at 5 and 8, `+2.0%` at 0), so
loop placement is not it.

Every leaf on this path holds one or two points -- `52,876` and `71,894` of
them at speeds 5 and 8, against `16,407` and `22,169` at speed 0 -- so the
per-leaf shift and mask tables looked like the cost. Reading leaves of up to
two points field by field instead, the pre-round shape, measured worse:
`+7.7%` cycles and `+3.5%` instructions at speed 8 on Linux, and on Windows
`-0.6%` at speed 8 and `+1.3%` at speed 5 with the untouched encode moving
`+1.8%` -- nothing. Built on `probe/small-leaf-field-by-field`; not taken.
The tables pay even on two points.

AMD uProf on the Windows binaries (Zen 5, `cpi` config: two events, no
multiplexing; `decode a=ff speed 8`, 300 iterations, pinned, both orders)
puts the loss outside the code the round changed:

| Function | Cycles | Instructions | IPC |
| --- | ---: | ---: | --- |
| whole process | `+3.7..+4.0%` | `-1.9%` | `2.87 -> 2.71` |
| `decode_internal` (the leaf walk) | `-2.3..+1.4%` | `-1.0..-2.5%` | about level |
| `decode_number` | `+10..+16%` | level | `3.01 -> 2.59` |

`decode_number` is byte-identical in the two builds' assembly. With every
function aligned to 64 bytes (`-C llvm-args=-align-all-functions=6`) its
placement stops mattering and the picture holds: `decode_internal` `-3.5%`
cycles, `decode_number` `+15%` at the same instructions, and its mispredicted
branches go from `6.2` to `8.3` per thousand instructions (`branch` config).
Its branches are the per-bit entropy decode of the numbers stream, which the
predictor can call only through global history, and the rewritten leaf loop
beside it changes that history. The same alignment moves the whole-run
figures to `-5.2%` at speed 0, `-0.7%` at speed 5 and `+1.8%` at speed 8:
how much of the round shows on Windows is a matter of code placement and
predictor state, not of the leaf path being slower.

Task 893 closes as explained: nothing in round 135 to undo. Making
`decode_number`'s bit decode less branchy is the lever if this path matters,
and would help both systems.

## Single-Component KD-Tree Unpack And 12-Byte CornerTable SinkSlot

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit) and Windows CPU-0 (`rustc 1.100.0`). Safe Rust
(`unsafe_code = "forbid"` in `draco-core`). Measured over `f7123327`.

### Changes landed

1. **Single-component fast arm in `kd_tree_attributes_decoder::unpack_rows`:**
   disassembly of `write_u32_components_from_decoded` showed LLVM lowering the
   runtime-length inner `zip` loop for `DataType::Uint32` (`W = 4`, little-endian
   identity) into `200,000` PLT `memcpy` calls of 4 bytes each (`Bi = 200,079`
   on `cg-rgbd-dec 5`). Adding a `num_components == 1` arm mirroring
   `kd_tree_attributes_encoder::pack_dense` eliminates all `200,000` indirect
   `memcpy` calls (`Bi: 200,079 -> 79`), cutting `cg-rgbd-dec 5` by `-3.50M Ir`
   (`-3.40%`) and `-700k Bc`.
2. **12-byte `SinkSlot` and branchless `slot_of` in `CornerTable::break_non_manifold_edges`:**
   shrank `SinkSlot` from 24 bytes (`u64` stamp + `[CornerIndex; 2]` + `u8` len
   + padding) to 12 bytes (`u32` stamp + `[CornerIndex; 2]` with
   `corners[1] == INVALID_CORNER_INDEX` as the single-entry sentinel, resetting
   on `u32::MAX` overflow), halving `sink_slots` memory and zero-fill traffic
   (`816 KiB -> 408 KiB` on Bunny), and replaced `if v == INVALID_VERTEX_INDEX`
   with branchless `v.0.min(invalid_slot_u32) as usize`. Cuts `cg-bunny-enc 5`
   by `-2.03M Ir` (`-1.50%`) and `-351k Bc`.

### Diagnostics and rejected variants

- **`try_resize` + `as_chunks_mut::<12>()` vs `try_fill_with` + `extend_from_slice` in `inverse_transform_strided_u32` (rejected):**
  replacing `try_fill_with` with `try_resize` cut `cg-rgbd-dec 5` by `-2.27M Ir`
  (`99.54M -> 97.27M`), but paired 4+4 Windows CPU-0 clocks regressed decode by
  `+0.5%..+1.8%` across `xyz` (`+1.81% / +1.53%`), `pos+rgb` (`+1.46% / +1.69% / +1.58%`),
  `rgbd speed 5` (`+0.67% / +0.79%`), and `lidar5` (`+0.68% / +0.54%`) because
  `try_resize` zero-fills `2.4 MB` before overwriting it. Reverted.
- **64-point stack-batched `try_fill_with` (`[[u8; 12]; 64]`, rejected):**
  cut `cg-rgbd-dec 5` by `-2.00M Ir` (`99.54M -> 97.54M`) without upfront
  zero-fill, but copying 768 bytes through a stack buffer added `3,125` `memcpy`
  calls (`Bi: 79 -> 3,205`) and regressed Windows CPU-0 decode on `xyz`
  (`+4.07% / +2.53%`) and `pos+rgb` (`+0.87% / +1.53%`). Reverted.
- **Small-fan stack scan (`SMALL_FAN_CAP = 16`) with lazy `sink_slots` in `CornerTable::break_non_manifold_edges` (rejected):**
  avoided allocating `sink_slots` on low-valence meshes, but the variable-length
  inner loop added `+5.81M Ir` (`135.27M -> 141.08M`) and `+281k Bcm`
  (`874.5k -> 1,155.8k`) on `cg-bunny-enc 5`. Direct paired 3+3 Windows CPU-0
  clocks (`seen_small` vs 12-byte `SinkSlot`) showed 12-byte `SinkSlot` wins
  Bunny speed 4 (`-4.03%`) and speed 5 (`-7.83%`) with half the code.
- **Multi-attribute pass fusion diagnostic:** after `unpack_rows`,
  `write_u32_components_from_decoded` is only `1.20M Ir` (`1.2%` of `cg-rgbd-dec 5`,
  `~0.09 ms`) and extra encoder attribute passes add only `0.09–0.28 ms`
  (`xform=0.93 ms` for `xyz` vs `1.02–1.21 ms` for `lidar4`/`rgbd`/`lidar5`/`pos+rgb`)
  because `3.2–4.8 MB` fits inside L3 cache. Deferring `Uint*` decoding out of
  `decode_attributes` would alter the low-level decoder contract for `< 1%`
  headroom, so separate passes were kept.
- **Tracked `.drc` corpus manifoldness survey (109 files):** `88` meshes, `20`
  point clouds, `1` malformed fixture. Of the `88` meshes, `82` (`93.2%`) are
  clean manifold (hitting the fused `VertexCornersStatus::Populated` fast path),
  `6` (`6.8%`) split non-manifold vertices, `0` have degenerate faces, and only
  `1` (`1.1%`) has max vertex valence `> 16` (`worst = 36`).

### Callgrind (`--branch-sim=yes`, 200k points / Bunny, `f7123327` → final)

| Case | `f7123327` (`Ir / Bc / Bcm`) | Final (`Ir / Bc / Bcm`) | Delta (`Ir`) |
| --- | ---: | ---: | ---: |
| `cg-rgbd 5` (ctrl) | `219.00M / 34.29M / 2,804,258` | `219.00M / 34.29M / 2,804,283` | `0.00%` |
| `cg-rgbd-dec 5` | `103.04M / 11.33M / 1,070,289` | `99.54M / 10.63M / 1,070,307` | `-3.50M (-3.40%)` |
| `cg-xyz 5` (ctrl) | `154.56M / 25.25M / 2,086,532` | `154.56M / 25.25M / 2,086,659` | `0.00%` |
| `cg-rgb6 5` (ctrl) | `192.43M / 30.47M / 2,253,866` | `192.43M / 30.47M / 2,253,879` | `0.00%` |
| `cg-bunny-enc 5` | `135.27M / 30.30M / 874,532` | `133.24M / 29.95M / 877,560` | `-2.03M (-1.50%)` |
| `cg-bunny-dec 5` (ctrl) | `20.81M / 3.85M / 81,212` | `20.81M / 3.85M / 81,194` | `0.00%` |

### Paired 4+4 Windows CPU-0 Timings (`BCCBBCCB`, `f7123327` → final)

All 18/18 FNV-1a hashes matched; cloud encodes (`-0.89%..+0.56%`) and
`bunny speed=10` (`+0.50% / +0.00%`) served as untouched controls.

| Case (`200k` points / Bunny) | Base → cand (ms) | Delta |
| --- | ---: | ---: |
| `rgbd dim=4` (`a=0`) dec speed 0 / 5 / 8 | `7.97→7.74` / `8.57→8.30` / `8.38→8.11` | `-2.82 / -3.21 / -3.22%` |
| `rgbd dim=4` (`a=ff`) dec speed 0 / 5 / 8 | `7.96→7.72` / `8.57→8.18` / `8.31→8.04` | `-2.89 / -4.44 / -3.31%` |
| `lidar dim=4` dec speed 0 / 5 / 8 | `5.60→5.62` / `4.88→4.80` / `4.88→4.72` | `+0.27 / -1.54 / -3.28%` |
| `lidar dim=5` dec speed 0 / 5 / 8 | `6.75→6.63` / `6.66→6.58` / `6.51→6.36` | `-1.63 / -1.28 / -2.23%` |
| `bunny` enc speed 0 / 4 / 5 / 8 / 10 | `26.88→26.68` / `11.71→11.43` / `9.87→9.43` / `7.67→7.33` / `2.00→2.01` | `-0.76 / -2.48 / -4.46 / -4.50 / +0.50%` |

Verdict: **landed**.

## Measured Hot-Path Deduplication Sweep (Task 886)

2026-12-15, WSL Callgrind (`--branch-sim=yes`, `opt-probe` release LTO, one
codegen unit) and Windows CPU-0 (`rustc 1.100.0`). Safe Rust
(`unsafe_code = "forbid"` in `draco-core`). Measured over `5c3eb619`.

The six duplications Round 130 left in place were built as four candidates
(the axis pick and `next_axis` together, the two quantization loops together)
and each gated on both Callgrind Ir/Bc/Bcm and alternating 4+4 paired Windows CPU-0
clocks (`BCCBBCCB`), reverting any consolidation that hurt instructions or
fat-LTO code layout.

### Landed

- **`KdTreeAttributesEncoder::pack_mapped_points`:** unified the `Int32`/`Int16`/`Int8`
  per-point packing loop and `pack_integer_attribute_fallback` into one
  `pack_mapped_points` helper while leaving the identity-mapped `pack_dense`
  fast path untouched. Also closes a missing `checked_mul` on signed attribute
  stride offsets. Shrinking the cold arms inside
  `transform_attributes_to_portable_format` cut `-200k` Ir on `cg-rgbd 5`
  (`219.00M -> 218.80M`) and `cg-xyz 5` (`154.56M -> 154.36M`) and `-400k` Ir
  on `cg-rgb6 5` (`192.43M -> 192.03M`), with `0` Ir delta on `cg-rgbd-dec 5`
  (`99,541,736`), `cg-bunny-enc 5` (`133,238,063`), and `cg-bunny-dec 5`
  (`20,811,487`). Paired 4+4 Windows CPU-0 cloud medians stayed flat
  (`-0.30%..+0.91%`, all 18/18 FNV-1a hashes identical).

### Tested and rejected

| Candidate deduplication | Callgrind delta vs `5c3eb619` | Paired 4+4 Windows CPU-0 clocks | Verdict |
| --- | ---: | ---: | --- |
| `encode_split_halves` + `decode_split_halves` (`Option<(u32, u32)>`) | `cg-rgbd 5` `+1.17M Ir / +453k Bc / +109k Bcm`; `cg-rgbd-dec 5` **`+4.77M Ir`** (`+4.79%`) | not promoted (clear Ir/inlining regression) | **rejected** |
| `pick_best_axis_by` closure + cross-module `bit_utils::next_axis` | `cg-rgbd-dec 5` `+991k Ir / +125k Bc` (`-76k Bcm`) | `rgbd` dec `+2.27..+3.65%`; `xyz` / `raw kdtree` enc `+1.35..+2.15%` | **rejected** |
| `attribute_quantization_transform` `quantize_scalar` / `dequantize_*_to_le_bytes` / 3-comp loop consolidation | `cg-rgbd-dec 5` `0` Ir; `cg-bunny-enc 5` `-70k Ir` | repeatable across two 4+4 runs: `xyz` enc `+2.4..+4.4%`, `rgbd` speed 5 dec `+2.3..+2.8%`, `raw kdtree dim=3` (untouched) `+2.0..+2.3%`, `bunny` speed 5/8 `+3.4..+3.8%` (fat-LTO code-layout shift) | **rejected** |

Verdict: **landed** (`pack_mapped_points` kept; the remaining four hot-path
consolidations reverted after measuring Ir or fat-LTO layout regressions).

## Alternating Batched Rounds In The Perf-Suite Harnesses

2026-12-16, Windows, Ryzen AI 7 350 pinned to CPU 0, C++ Draco 1.5.9 release,
`rustc 1.100.0`. The code measured is `750c7f4f` throughout; only the
harnesses change, in the commit that adds this round.

The question was not how fast either side is but how much a perf-suite cell
moves between two runs of the same build. Four of the harnesses timed a cell
weakly: the encode/decode matrix, grid encode and the seeded sweep took the
mean of 5-10 single calls with no warm-up, real models the median of 5-21
single calls, and all of them ran C++ first and Rust second. `model_matrix`
and `point_cloud_matrix` already batched, but in the same fixed order.

`bench::paired` now times every one of them: each side warms up for 2 ms of
calls, the fastest of which sizes a batch of at least 2 ms, then nine rounds
alternate which side goes first. A cell is the median per side and the
interquartile range of the per-round ratios. The C++ profilers return
nanoseconds where they rounded to whole microseconds.

### Noise, run to run

Old and new harnesses ran alternately, `O N O N`, twice. For each cell, the
figure below is |ln(ratio_a / ratio_b)| between the two runs of a pair. It is
the share by which the same cell's C++/Rust ratio moved, given as the median /
p90 / max over all 508 cells. The steps covered are the seeded sweep (its
three runs reduced to their median), `model_matrix` at speeds 4 and 10, large
sequential, point clouds, real models, grid encode and the encode/decode
matrix.

| Pair | Old harness | New harness |
| --- | ---: | ---: |
| first `O N O N` | `3.91 / 17.56 / 97.23%` | `3.57 / 13.09 / 38.82%` |
| second `O N O N` | `2.85 / 14.54 / 40.21%` | `3.02 / 12.52 / 50.21%` |

The first new pair used min..max ranges, seven rounds and a one-call warm-up.
It is listed because its cells were timed the same way as the final version's
except for those three. By table, the second pair:

| Table | Old | New |
| --- | ---: | ---: |
| seeded sweep | `3.91 / 15.56 / 34.28%` | `3.56 / 10.70 / 28.27%` |
| real models | `5.20 / 23.42 / 40.21%` | `3.52 / 13.82 / 24.73%` |
| model matrix | `2.48 / 7.07 / 7.38%` | `1.54 / 4.37 / 6.39%` |
| encode/decode matrix | `1.68 / 5.08 / 8.42%` | `1.99 / 8.85 / 22.53%` |
| point clouds | `1.10 / 2.77 / 5.52%` | `2.19 / 32.42 / 50.21%` |

The tail shrank where single calls had been timed: real models and the
sweep, and the 97% encode/decode outlier is gone. The median cell barely
moved. What is left is mostly not noise inside a run. In-run, the round
ratios' quartiles sit a few percent apart, but two runs of one build still
disagree by 3-4% on the median cell. Rounds inside one process cannot remove
a difference between processes. The sweep already runs three times for this
reason.

The point-cloud row is the clearest case. In one of the four new runs, the C++
kd-tree decoder ran 30-55% slower for the whole run: volume pos+rgb 20,000
points at speed 0 took `2,013` us against `1,286-1,318` in the other seven
runs. Rust decode in that run, and both encoders, were where they always are.
The quartiles were tight, so it was a steady state of that process, not
interrupted rounds. It was seen once in eight runs, and whether the new
warm-up makes it likelier is not established. The old harness never showed
it in four runs.

### What the new figures mean against the old

The two harnesses do not report the same ratio. The figures below compare
the final full perf-suite run of the new harness with the median of five
old-harness runs, all on the same code. Each cell's shift is
ln(new / old median). A table's figure is the median of its cells' shifts,
followed by the smallest and the largest:

| Table | Cells | Median | Min .. max |
| --- | ---: | ---: | ---: |
| grid encode | 8 | `+9.4%` | `-0.3 .. +31.1%` |
| encode/decode matrix, encode | 33 | `+7.3%` | `-8.3 .. +20.4%` |
| encode/decode matrix, decode | 33 | `+2.2%` | `-21.2 .. +8.7%` |
| model matrix, encode | 6 | `+2.9%` | `+0.3 .. +9.2%` |
| model matrix, decode | 6 | `+4.1%` | `-0.1 .. +21.9%` |
| point clouds, encode | 32 | `+0.1%` | `-3.5 .. +5.4%` |
| point clouds, decode | 32 | `+0.8%` | `-3.1 .. +31.2%` |
| seeded sweep, encode | 132 | `+0.2%` | `-21.7 .. +24.5%` |
| seeded sweep, decode | 132 | `+0.2%` | `-17.6 .. +16.4%` |
| large sequential, encode | 3 | `-6.1%` | `-15.5 .. -4.8%` |
| large sequential, decode | 3 | `-2.7%` | `-5.5 .. -1.8%` |
| real models, encode | 44 | `-3.0%` | `-22.4 .. +22.2%` |
| real models, decode | 44 | `+3.3%` | `-18.5 .. +26.8%` |

The largest single rises are on small, fast cells:

- grid encode at 100x100: `2.57x -> 3.50x` at speed 10 and `1.82x -> 2.35x`
  at speed 5;
- the speed-10 bunny decode in the model matrix: `2.62x -> 3.26x`.

On these cells the old harness timed Rust before it settled, and always second.
Sequential point-cloud decode, for one, read `250` us where it reads `200` now.
Large sequential encode is the one table that moved the other way. Its
largest drop is grid600, `4.98x -> 4.26x`. The tables in `PERFORMANCE.md`
were taken with the old harnesses. A refresh from a new run therefore moves the small cells by
the method change alone, and the method text beside each table needs the
same refresh.

`BENCH_TRACE=1` prints every cell's batches and per-round samples. That is how
the bimodal C++ encode (`18.5` or `26` ms on the larger sweep meshes) and the
too-short warm-up were found.

Verdict: **landed**. The tail of run-to-run disagreement is down a quarter to
a third, and every cell now reports its in-run spread. The median cell is
unchanged, because its remaining noise sits between processes.

## Where A Mesh Decode Spends Its Time Against C++

2026-12-16, WSL on the Ryzen AI 7 350 (one core pinned with `taskset`), code at
`d262dcb6`. C++ Draco 1.5.9 built in WSL with gcc `-O3 -DNDEBUG -g`, Rust
`decode_drc` in the release profile plus line tables. Both sides decode the same
two streams, the Stanford bunny (`bun_zipper.ply`, 69,451 faces, 10-bit
positions) encoded by the 1.5.9 CLI at `-cl 10` (speed 0, valence EdgeBreaker,
constrained multi-parallelogram) and `-cl 3` (speed 7, standard EdgeBreaker,
parallelogram).

The question: the real-models table has its smallest margins over C++ on this
mesh's decode at speeds 0-7 (`1.18-1.44x`), so where does the Rust decode spend
what it spends, and where does it spend more than C++?

Per decode, clock from 300 decodes alternated over three rounds, the counters
from `perf stat` over the same 300, instructions from callgrind as two decodes
minus one:

| | Clock | Cycles | Instructions (callgrind) | Branch misses | L1D load misses |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust, speed 0 | `4.78` ms | `23.2M` | `88.2M` | `152k` | `409k` |
| C++, speed 0 | `5.98` ms | `29.2M` | `78.0M` | `199k` | `480k` |
| Rust, speed 7 | `2.79` ms | `13.8M` | `40.1M` | `100k` | `615k` |
| C++, speed 7 | `3.00` ms | `14.8M` | `37.9M` | `81k` | `527k` |

**Instruction counts point the wrong way.** Rust executes 13% more instructions
at speed 0 and is 1.25x faster on the clock; C++'s time goes to misses, not
work. A round that optimizes this decode by callgrind `Ir` alone is aiming at
the wrong counter. By phase (callgrind inclusive), the extra instructions sit in
connectivity (`22.8M` against `17.2M` at speed 0, `14.9M` against `12.3M` at
speed 7) and, at speed 0, in the constrained multi-parallelogram prediction
(`30.8M` against `26.6M`). The attribute phase as a whole is smaller than C++'s
at speed 7 (`23.0M` against `25.6M`).

At speed 7 the margin is thinnest, `1.07x`, and there Rust misses more of both
kinds. `perf record` places them, per decode:

| Branch misses | Rust | C++ |
| --- | ---: | ---: |
| rANS symbol decode | `29.2k` | `29.6k` |
| depth-first attribute traversal | `19.7k` | `20.1k` |
| EdgeBreaker symbol pre-decode (`decode_symbol_stream`, inlined) | `17.6k` | -- |
| connectivity reconstruction | `20.6k` | `18.6k` |
| parallelogram prediction | `6.2k` | `6.2k` |

Everything but the EdgeBreaker symbols is at parity. Rust reads the whole
symbol sequence into a `Vec` first -- a `(raw & 1) == 0` branch and a `match`
jump table per symbol -- and then branches on each symbol again while
rebuilding the table; C++ reads each symbol where it is used and branches once.
The pre-decode loop is the whole `+19k`. Its branches have no reason to exist:
inside the 8-byte fast path the suffix bits are always present, so the length
is `1 + 2 * (raw & 1)` and the symbol an 8-entry table lookup on
`raw & (7 * (raw & 1))`, with one predictable check for the invalid patterns.
At ~15 cycles a miss that is about `0.26M` cycles, ~2% of the decode.

| L1D load misses | Rust | C++ |
| --- | ---: | ---: |
| depth-first attribute traversal | `172k` | `176k` |
| parallelogram prediction | `65k` | `67k` |
| connectivity reconstruction | `95k` | `39k` |
| `assign_points_to_corners` | `66k` | `25k` |
| `try_set_num_faces` | `21k` | -- |

Again parity outside connectivity, and there Rust misses `+118k` more. The
lines are Vec writes (`mod.rs:1966`, the push path) inside reconstruction, the
face writes of `set_faces_from_corner_vertices`, and the zero fill of the face
array that `try_set_num_faces` does before those writes overwrite it. Fresh
pages written twice -- once zeroed, once filled -- is the shape; which arrays
C++ avoids touching twice is not yet established, and that comparison is the
next step.

Speed 0 needs no round of its own: Rust is ahead by 1.25x on gcc's build with
fewer misses of both kinds, so the real-models table's `1.20x` there is MSVC's
reference, not a Rust shortfall.

Verdict: **diagnostic**. Two candidates, both in EdgeBreaker connectivity, both
aimed at misses rather than instructions: a branchless symbol pre-decode
(~2% at speed 7, by miss count), and the doubled writes behind `+118k` L1
misses in reconstruction and point assignment.

## Branchless EdgeBreaker Symbol Pre-Decode

2026-12-16, same stand as the round above: WSL, one pinned core, the bunny at
speed 7 (standard EdgeBreaker) and speed 0 (valence, which never reads this
sequence) as the control, parent `c4fde4c7`.

`decode_symbol_stream` read each traversal symbol with a branch on its low bit
and then a `match` from the bit pattern to the symbol id -- two unpredictable
branches per symbol, where C++ has none before the reconstruction switch. Inside
the 8-byte fast path both are arithmetic: the length is `1 + 2 * (raw & 1)` and
the symbol an 8-entry table lookup on `raw & (7 * (raw & 1))`. A three-bit
pattern always has its low bit set, so every reachable index is a valid symbol
and the old error arm for an invalid pattern could never be taken; it is gone,
and the one remaining check is the predictable end-of-sequence bound.

Per decode, `perf stat` over 300 decodes, four rounds, order rotated:

| | Branch misses | Cycles, per pair |
| --- | ---: | ---: |
| speed 7 | `100.2k -> 82.0k` | `-0.5%`, `-0.7%`, `-2.5%`, `-2.4%` |
| speed 0 (control) | `152.2k -> 152.2k` | `-0.6%`, `-0.6%`, `0.0%`, `+0.2%` |

C++ 1.5.9 sits at `81.4k` on the same stream, so the symbol read is now at
parity and the remaining branch-miss counts match function by function. The
cycle gain is the ~2% the miss count predicted, at the edge of what a pair
resolves; L1 misses did not move. Decoded output is byte-identical to the parent
on every tracked `.drc` and the bunny at all eleven levels, and the 77
truncations of those streams fail with the same error text. Swapping L and R in
the table fails 7 of the `drc_edge_cases_test` cases.

Verdict: **landed**. The other candidate of the diagnostic round, the doubled
writes behind `+118k` L1 misses in connectivity, is untouched.

## Fusing The Corner-Table Check Into The Face Copy

2026-12-16, same stand, bunny at speed 7, parent `f6a00ca8`. The second
candidate of the diagnostic round above: `+118k` L1 misses in connectivity
reconstruction and point assignment, guessed there to be fresh memory written
twice.

The guess does not survive callgrind's cache simulation, which attributes by
inlined source rather than by symbol. Writes are not the gap: reconstruction
and assignment miss on `72k` writes in Rust against `84k` in C++ (C++ fills
both corner maps with the sentinel in `CornerTable::Reset` before decoding into
them, which Rust does not). The read gap is `53k` against `15k`, and `26k` of
it is one call: `assign_points_to_corners` runs `is_index_consistent` before it
copies the faces out of the table, a scan of both corner maps -- `1.67` MB on
this mesh, past L2 -- that upstream has no counterpart for. The attribute
traversal after it relies on that scan (`already_validated`) and indexes
per-vertex arrays by table ids, so under `forbid(unsafe_code)` it stays.

The ceiling, with the scan disabled (`black_box(false)`, not shippable):
`-0.83M` instructions and `-26.6k` L1 misses per decode, cycles
`-0.6..-4.4%` over six pairs, median about `-1.4%`.

The scan cannot move to the writes: `CornerTable`'s maps are public fields, so
a "checked" flag maintained by the setters could be bypassed. What can move is
the corner-to-vertex half, into the face copy that streams that map anyway,
leaving a scan of the opposite map alone -- half the ceiling at most. Two
shapes, built on `probe/fused-corner-vertex-check`:

| Fused loop | Instructions | L1D read misses (sim) | Cycles, six pairs |
| --- | ---: | ---: | ---: |
| face by face, three checks per face | `+0.78M` | `-13k` | `0.0..+2.5%` slower |
| one element at a time over both flattened arrays | `+0.43M` | `0` | `-4.8..+2.2%` |

Neither vectorises. The separate scan is an OR of biased compares that LLVM
turns into SSE2; folded into a copy, the copy loses its own vectorisation
and runs at ~4.5 instructions per element, which costs what the saved pass
would have bought -- in the first shape, more. The second shape also misses on
reading the map exactly as often as the two separate passes did.

Verdict: **null**. The connectivity L1 gap to C++ is the consistency scan, worth
~1.4% at most, and reading the map once instead of twice did not reach any
of it. A fused loop that keeps the copy vectorised would be the next attempt;
the probe branch is where to start.

## Fixed-Dimension KD-Tree Walks For Dims 7 And 8

2026-12-16. The KD-tree coders specialize their walk, partition and axis
masks for a dimension known at compile time, and stopped at 6: dims 7 and 8
took the generic walk and scalar partition, which the dimension sweep showed
as a jump of about `1.9x` above dim 6. This round adds 7 and 8 to the
`with_fixed_dim!` list and two axes to `partition_fixed`; nothing else needed
to change, since every specialized path was already written over `DIM`.

Raw KD-tree, `200k` random 14-bit points, 20 iterations per process, four
pairs with the order rotated, WSL `perf stat` on one pinned core; streams
identical (same FNV on both sides).

| Cell | Cycles | Pairs | Instructions |
| --- | ---: | --- | ---: |
| encode dim 7, cl 6 | `-39.5%` | `-39.1..-39.7` | `-49.0%` |
| encode dim 8, cl 6 | `-41.1%` | `-41.0..-41.3` | `-44.7%` |
| encode dim 8, cl 5 | `-40.4%` | `-40.2..-40.7` | `-43.4%` |
| decode dim 7, cl 6 | `-27.8%` | `-27.5..-28.7` | `-36.7%` |
| decode dim 8, cl 6 | `-30.5%` | `-29.7..-31.4` | `-36.4%` |
| control: encode dim 6 | `-0.9%` | `-0.4..-1.8` | `+0.1%` |
| control: encode dim 4 | `-0.3%` | `0.0..-0.6` | `+0.1%` |
| control: decode dim 6 | `+0.4%` | `-0.4..+2.7` | `0.0%` |

The two instances cost the encoder module of `drc-wasm` `+42.8 KB` raw and
`+9.0 KB` gzip (`+3.4%`), `+6.9 KB` of it on the encoder side alone, for
dimensions a browser rarely encodes. The new arms are left out on `wasm32`,
which brings the module back to the base size to five bytes of gzip.

`fixed_walks_match_generic_walks_byte_and_order_for_dim_3_to_8` and the
other dimension sweeps in the module now run 7 and 8; reading axis 7 for
axis 6 in the partition fails three of them.

Verdict: **landed**.

## Binary rABS Refill Without A Branch

2026-12-16. Follows task 893: uProf put the Windows loss after round 135 on
mispredicted branches in `decode_number`, whose bits come from binary rABS.
Each rABS bit read first refills the state with a byte when it has fallen
below `l_base`, and whether it has depends on the bits decoded -- a branch
taken about every eighth bit, at no pattern a predictor can learn. While
bytes remain one byte always suffices (the state never falls below `16`
from a state at or above `l_base`), so the refill can load the byte
unconditionally and keep it by a select; the old loop stays behind a branch
that runs only once the bytes are gone or for a state built outside the
window, which keeps every result the loop's. A differential test against
the loop over arbitrary buffers, offsets, probabilities and states,
including the boundary states, pins it; dropping the fallback or making the
refill condition `<=` fails it.

The shape of the select decided the round. Four variants on
`probe/branchless-rabs-refill`, against main on WSL (`perf stat`, four
pairs, order rotated, streams identical):

| Variant | rgbd s8 | rgbd s5 | rgbd s0 | bunny s0 | Instructions (rgbd) |
| --- | ---: | ---: | ---: | ---: | ---: |
| A: clamp the offset, select byte and offset | `+13.0%` | `+5.5%` | `+6.8%` | `+1.4%` | `+24..+34%` |
| B: one bounds compare, select | `+0.8%` | `-6.2%` | `-3.5%` | `+1.3%` | `+12..+18%` |
| C: B with the compare folded into `get` | `+2.8%` | `-6.2%` | `-4.5%` | `+2.0%` | same as B |
| **D: predicted bytes-left branch, then select** | **`-0.7%`** | **`-5.4%`** | **`-3.1%`** | **`-0.1%`** | `+11..+16%` |

Branch misses fall `23-31%` in every variant; what separates them is how
many instructions the select costs. A turned a 17-instruction bit into 34
and lost everywhere; D moves the bounds question to a branch that changes
once per stream and pays for the rest with the mispredicts it removes.
Speeds 5 and 0 gain most because each bit plane of the folded coder is its
own rABS decoder, where nothing else hides the refill branch. EdgeBreaker
mesh decode (bunny s7) is level.

D on Windows (CPU 0, whole runs, six rounds, against current main):

| Cell | Median | Pairs |
| --- | ---: | --- |
| rgbd decode s8 | `-1.0%` | `-0.8..-1.5`, one `+19` outlier |
| rgbd decode s5 | `-3.6%` | `-2.7..-5.3` |
| rgbd decode s0 | `-0.9%` | `-0.8..-1.4`, two `+22` outliers |
| bunny s7 decode | `-4.4%` | `-1.2..-4.7` |
| bunny s0 decode | `-0.8%` | `-5.0..+1.6` |

Against the Windows loss of task 893 this more than recovers speed 5
(`+1.8%` then) and a third of speed 8 (`+3.0%`); round 135's own layout
effect on speed 8 stays.

Verdict: **landed**.

## Outline Cold rABS Refill And Register-Local LSB32 Decode

Commit references in the following four entries identify the corresponding
commits after the history rewrite.

2026-12-16. Measured on top of `750b8320`. After round 143 landed variant D,
disassembly of `decode_number` and `RAnsBitDecoder::decode_next_bit` showed
why instruction count had jumped `+11..16%`: `read_normalize` was marked
`#[inline(always)]`, pulling the 48-byte cold multi-byte loop into the middle
of `decode_next_bit`, which in turn lacked `#[inline]` and stayed out-of-line
behind a `call`/`ret` with two memory stores to `self.state` and a reload of
`self.l_base` on every bit.

First attempted a 32-byte `&[u8; 32]` window fast path in
`decode_least_significant_bits32` with `pos.wrapping_sub(1) & 31` indexing
(`probe/rabs-lsb32-window`, `820c54ab`). Despite cutting instructions on
`rgbd s8` by `-4.83%`, it regressed cycles: `+1.36%` (`+0.7..+1.6`) on
`rgbd s8` and `+2.36%` (`+1.9..+5.5`) on `rgbd s5` (control), with
`bunny s7`/`s0` flat (`+0.01%`/`-0.04%`). Disassembly showed two causes:
`pos.wrapping_sub(1) & 31` added `lea -1` + `and $0x1f` (2 cycles) onto the
critical refill dependency chain, and the 12-instruction window prologue
bloated `decode_number` for the ~75% of KD-tree calls that read only 1-2 bits.

Instead, keeping the simple `buf.get(offset.wrapping_sub(1))` check and
fixing the codegen directly won across all point-cloud speeds:
1. Outlined `AnsDecoder::read_normalize_cold` (`#[cold] #[inline(never)]`) so
   the hot path is ~15 instructions with no unconditional jump over the `None`
   arm, and skipped the cold call when `buf_offset == 0`.
2. Kept `x = self.state` in a local register inside
   `rabs_desc_read_with_lbase` (one store to `self.state` per bit) and added
   `rabs_desc_read_p1_default_lbase` with immediate `ANS_L_BASE` for
   `RAnsBitDecoder`.
3. Added `#[inline]` to `RAnsBitDecoder::decode_next_bit`, and kept `buf`,
   `offset`, `state`, `p`, and `acc` in local registers across the `0..nbits`
   loop of `decode_least_significant_bits32` so no `self` fields spill or
   reload per bit.

Differential tests (`ans::tests::rabs_read_matches_the_normalization_loop` and
`rans_bit_decoder::tests::decode_least_significant_bits32_matches_bit_by_bit`)
pin bit-for-bit, state-for-state, and offset-for-offset equivalence across
widths `1..=32`, probabilities `1..=256`, boundary states, and out-of-range
offsets; mutating `state < ANS_L_BASE` to `<=` fails immediately on
`offset=1, prob_one=1, init_state=4096, nbits=1`.

WSL `perf stat` (`taskset -c 2`, 4 alternating pairs, against `750b8320`,
streams byte-identical):

| Cell | Cycles | Pairs | Instructions | Branch misses |
| --- | ---: | --- | ---: | ---: |
| rgbd dec s8 | **`-2.79%`** | `-3.5..-2.5` | `-7.69%` | `+0.89%` |
| rgbd dec s5 | **`-2.90%`** | `-3.1..-2.6` | `-5.08%` | `-3.46%` |
| rgbd dec s0 | **`-1.73%`** | `-2.1..-1.5` | `-3.55%` | `-1.18%` |
| bunny s7 | `+0.64%` | `+0.3..+1.0` | `+0.04%` | `+0.24%` |
| control: bunny s0 | `+0.07%` | `-0.1..+0.6` | `+0.48%` | `-0.15%` |

Windows CPU 0 (whole runs, 6 alternating rounds, against `750b8320`):

| Cell | Median | Pairs |
| --- | ---: | --- |
| rgbd dec s8 | **`-1.14%`** | `-2.9..-0.3`, one `+0.0`, one `+8.5` (standalone 6-round check `-2.35%`) |
| rgbd dec s5 | **`-0.93%`** | `-3.4..+2.1` |
| rgbd dec s0 | **`-4.17%`** | `-4.6..-1.9`, plus one `-24.3/+23.4` thermal pair |
| control: rgbd enc s8 | `-0.94%` | `-1.2..-0.9`, one `+3.2` |
| bunny s7 | `-0.81%` | `-2.0..+2.8` |
| bunny s0 | `+0.86%` | `-2.3..+3.0` |

Rejected 32-byte window branch: `probe/rabs-lsb32-window`.

Verdict: **landed**.

## Two-Way Lockstep FoldedBit32Decoder

2026-12-16. Measured on top of `8d9246da`. The probe was
`probe/folded-2way-decode` at `01077792`. In
`FoldedBit32Decoder::decode_least_significant_bits32`, each
bit plane has its own independent `RAnsBitDecoder`. Tested pairing consecutive
planes via `as_chunks_mut::<2>()` and `RAnsBitDecoder::decode_next_bit_pair`
(combined `Some`/`Some` refill check and `xa.min(xb) < ANS_L_BASE` cold-path
guard) to overlap two rABS dependency chains explicitly.

WSL `perf stat` (`taskset -c 2`, 4 alternating pairs, against `8d9246da`,
streams byte-identical):

| Cell | Cycles | Pairs | Instructions | Branch misses |
| --- | ---: | --- | ---: | ---: |
| rgbd dec s5 | `+7.07%` | `+5.7..+7.9` | `+3.34%` | `+12.97%` |
| rgbd dec s0 | `+5.09%` | `+4.6..+5.3` | `+2.61%` | `+9.33%` |
| control: rgbd dec s8 | `-0.43%` | `-1.1..+0.6` | `+0.00%` | `+1.03%` |
| bunny s7 | `+0.92%` | `+0.2..+1.3` | `+0.01%` | `-0.52%` |
| control: bunny s0 | `-0.26%` | `-0.5..-0.2` | `+0.00%` | `-0.43%` |

The 1-bit loop already has no loop-carried dependency across planes other than
the 1-cycle `result = (result << 1) | bit`, so Zen 5's out-of-order engine
already overlaps consecutive bit planes. Pairing adds a pair-loop entry branch
and an unpredictable odd-`nbits` remainder branch on short (`nbits` = 1-3)
KD-tree numbers, adding `+9.3-13.0%` branch misses and `+5.1-7.1%` cycles.

Probe branch: `probe/folded-2way-decode`.

Verdict: **rejected**.

## L1-Chunked Vectorized Corner-Table Check And Face Copy

2026-12-16. Measured on top of `43d0ca4d`. Follows round 141
(`probe/fused-corner-vertex-check`), where fusing the corner-to-vertex
consistency check element-by-element into the face copy broke
auto-vectorization (`+0.43..0.78M` Ir) and measured null.

Instead of fusing the store and the OR-reduction into one loop,
`Mesh::set_faces_from_corner_vertices_below` now processes the flattened
`corner_to_vertex_map` in 1024-element (4 KiB) chunks: each chunk runs the
pure read-only SSE2-vectorized `any_index_exceeds` scan and then copies the
exact same 4 KiB slice into `self.faces` while it is still hot in L1D. Both
the scan and the copy stay vectorized, and `CornerTable::opposites_are_consistent`
handles the opposite-corner half.

WSL `perf stat` (`taskset -c 2`, 4 alternating pairs, against `43d0ca4d`,
streams byte-identical):

| Cell | Cycles | Pairs | Instructions | Branch misses |
| --- | ---: | --- | ---: | ---: |
| bunny s7 (300 iters) | **`-0.36%`** | `-0.8..-0.1` | `-0.54%` | `+0.05%` |
| bunny s0 (300 iters) | **`-0.73%`** | `-0.8..-0.4` | `-0.28%` | `+0.11%` |
| control: rgbd dec s8 | `-0.22%` | `-0.8..+0.6` | `+0.00%` | `+0.01%` |
| control: rgbd dec s5 | `+0.18%` | `-0.1..+0.5` | `-0.00%` | `+0.33%` |
| control: rgbd dec s0 | `+0.08%` | `-0.4..+0.5` | `-0.00%` | `+0.08%` |

Separate `L1-dcache-load-misses` check (`perf stat`, 300 iters):
- `bunny s7`: `184.60M -> 180.05M` (`-4.55M`, `-15.2k` L1 misses/decode, `-2.46%`)
- `bunny s0`: `123.01M -> 118.90M` (`-4.11M`, `-13.7k` L1 misses/decode, `-3.34%`)

Unit test `mesh::tests::set_faces_from_corner_vertices_below_matches_unfused_check_and_copy`
pins multi-chunk equivalence and out-of-bounds rejection across chunks and
trailing partial faces; skipping the `partial_face` check fails it on corner
2101.

Verdict: **landed**.

## Branchless One-Byte Refill In Multi-Symbol rANS Runs

2026-12-16. Measured on top of `afb6357b`. Profiling `branch-misses` on
`bunny_s7` and `bunny_s0` showed that `RAnsSymbolDecoder::decode_run`'s
`while state < l_base && offset > 0` refill loop accounted for `35.92%` of
all branch misses on `bunny_s7` and `16.88%` on `bunny_s0`. Unlike the
near-uniform 11-bit splat streams where the refill branch was almost always
taken (see earlier note), parallelogram-predicted mesh residuals average 3-6
bits/symbol, turning `state < l_base` into an unpredictable ~50/50 branch.

First attempted reusing `Lane::next`'s 4-byte `leading_zeros` refill across
`run_steps`, `run_buckets`, and `run_table` (`probe/rans-symbol-lz-refill`,
`cbe62dea`). Branch misses dropped `-36.80%` on `bunny_s7` and `-19.45%` on
`bunny_s0`, but cycles were flat (`+0.15%`, `-0.4..+0.5`) on `bunny_s7` and
regressed `+2.34%` (`+1.6..+2.4`) on `bunny_s0`: `bsr` + variable `shl`/`shr`
added ~9-10 cycles directly onto the single serial `state` dependency chain
(which 2-way `Lane::next` hides across two chains, but single-stream runs
cannot).

Replacing that with a 1-byte branchless refill (`refill_rans_one_byte`:
`buf.get(off.wrapping_sub(1))` + `cmov` on `s < l_base`, ~3 cycles on the
critical path) plus an outlined `#[cold] #[inline(never)] refill_rans_rest`
for the rare multi-byte or end-of-buffer tail won cleanly on both Linux and
Windows:

WSL `perf stat` (`taskset -c 2`, 4 alternating pairs, against `afb6357b`,
streams byte-identical):

| Cell | Cycles | Pairs | Instructions | Branch misses |
| --- | ---: | --- | ---: | ---: |
| bunny s7 (300 iters) | **`-3.18%`** | `-3.4..-2.7` | `+2.53%` | **`-36.01%`** |
| bunny s0 (300 iters) | **`-0.68%`** | `-0.8..-0.3` | `+2.78%` | **`-19.82%`** |
| control: rgbd dec s8 | `+2.04%` | `+1.9..+2.1` | `+0.00%` | `-0.10%` |
| control: rgbd dec s5 | `+1.98%` | `+1.0..+2.6` | `+0.00%` | `-0.27%` |
| control: rgbd dec s0 | `+2.54%` | `+2.0..+3.4` | `+0.00%` | `+1.88%` |

The `+2.0%` shift on the WSL `rgbd` controls carries `0.00%` instruction
delta (KD-tree does not call `RAnsSymbolDecoder`) and is a WSL binary
alignment shift; Windows CPU 0 (6 alternating rounds, independent linker
layout) confirms the mesh win and flat `rgbd` controls:

| Cell | Median | Pairs |
| --- | ---: | --- |
| bunny s7 | **`-3.29%`** | `-27.2, -6.7, -4.9, -1.7, -1.0`, one `+18.1` r1 outlier |
| bunny s0 | **`-1.55%`** | `-26.7, -3.8, -2.3, -0.8`, `+1.1, +1.5` |
| control: rgbd dec s8 | `-0.69%` | `-1.8..+1.1`, plus r1/r2 `-20.1/+12.7` |
| control: rgbd dec s5 | `+0.40%` | `-1.8..+1.7`, one `-12.6` |

Boundary differential test
`rans_symbol_decoder::tests::refill_rans_one_byte_matches_scalar_loop` pins
exact equivalence across `l_base`, offsets `0..=16`, and boundary states
including `state == l_base`; mutating `s < l_base` to `<=` fails immediately
on `l_base=16384, offset=1, state=16384`.

Rejected 4-byte `leading_zeros` branch: `probe/rans-symbol-lz-refill`.

Verdict: **landed**.

## KD-Tree Specialization Alternatives (SoA, Generic Walk, Dropping Const Axis)

2026-12-17. Measured on top of `89ccef93` (Windows, release `lto = "fat"`,
`codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`, pinned to CPU
core 0, 15 alternating rotated rounds per cell inside one process, streams
byte-identical across all variants). Tested four alternatives to the
`<DIM, AXIS>` specialization in `dynamic_integer_points_kd_tree.rs`:

1. **SoA (`SoaNoTransp` / `Soa+Transp`):** single flat `dim * num_points`
   buffer with contiguous per-axis planes, block bitmask `partition_soa` over
   stride-1 `&[u32]`, plane-by-plane batched swaps (direct swap on `n <= 32`),
   and `Frame8` (`[u32; 8]`) walk without `const DIM` or `const AXIS`.
2. **Generic without `const` (`GenericOpt`):** AoS `PointDVector`, `Frame8`
   stack (no `row` + `undo` log), block bitmask `partition_generic_large` and
   `chunks_exact_mut(dim)` scalar partition, dynamic `best_axis`, and
   `decode_leaf_rotated_32_dyn`.
3. **Hybrid (`GenOpt+FixB` and `GenWalkFixP`):** `GenericOpt` keeping
   `const DIM` only for `best_axis_fixed` (`GenOpt+FixB`) or only for
   `partition_fixed` (`GenWalkFixP`).
4. **Drop `const AXIS` only (`NoConstAxis`):** keep `const DIM` on walks,
   `best_axis_fixed`, and `partition_fixed::<DIM>`, but pass `axis: usize` at
   runtime instead of generating up to 8 `partition_fixed_axis::<DIM, AXIS>`
   copies per dimension (33 instantiations total).

Raw KD-tree, `200k` 14-bit points (random and low-transition structured),
encode medians in ms (`%` vs `FixedFull` baseline):

| Case (`200k`, 14b) | `FixedFull` | `GenericCur` | `GenericOpt` | `GenOpt+FixB` | `GenWalkFixP` | `SoaNoTransp` | `Soa+Transp` | `NoConstAxis` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `cl=6 dim=3` rand | `11.98` | `23.73` (`+98.0%`) | `16.07` (`+34.1%`) | `13.48` (`+12.5%`) | `15.13` (`+26.3%`) | `13.47` (`+12.4%`) | `14.17` (`+18.3%`) | **`11.31` (`-5.6%`)** |
| `cl=6 dim=4` rand | `12.90` | `25.48` (`+97.6%`) | `18.87` (`+46.4%`) | `14.77` (`+14.6%`) | `18.15` (`+40.8%`) | `14.62` (`+13.4%`) | `15.45` (`+19.8%`) | **`12.36` (`-4.1%`)** |
| `cl=6 dim=6` rand | `14.19` | `28.09` (`+98.0%`) | `21.02` (`+48.1%`) | `16.56` (`+16.7%`) | `19.88` (`+40.1%`) | `17.76` (`+25.2%`) | `18.93` (`+33.4%`) | **`13.58` (`-4.3%`)** |
| `cl=6 dim=7` rand | `15.50` | `28.92` (`+86.5%`) | `20.98` (`+35.3%`) | `16.85` (`+8.7%`) | `20.37` (`+31.4%`) | `18.29` (`+18.0%`) | `19.64` (`+26.7%`) | **`14.61` (`-5.8%`)** |
| `cl=6 dim=8` rand | `17.54` | `31.19` (`+77.8%`) | `22.13` (`+26.2%`) | `19.02` (`+8.4%`) | `21.25` (`+21.2%`) | `19.79` (`+12.8%`) | `21.55` (`+22.9%`) | **`16.61` (`-5.3%`)** |
| `cl=5 dim=8` rand | `14.04` | `23.81` (`+69.6%`) | `15.47` (`+10.2%`) | `15.40` (`+9.7%`) | `14.35` (`+2.2%`) | `17.40` (`+24.0%`) | `19.12` (`+36.2%`) | **`13.64` (`-2.8%`)** |
| `cl=6 dim=4` struct | `16.06` | `24.33` (`+51.5%`) | `27.43` (`+70.8%`) | `17.60` (`+9.6%`) | `27.13` (`+68.9%`) | `17.59` (`+9.5%`) | `18.61` (`+15.9%`) | `16.08` (`+0.1%`) |
| `cl=6 dim=8` struct | `37.52` | `54.21` (`+44.5%`) | `51.52` (`+37.3%`) | `39.02` (`+4.0%`) | `49.91` (`+33.0%`) | `36.84` (`-1.8%`) | `38.53` (`+2.7%`) | **`35.76` (`-4.7%`)** |

Decode medians (ms):

| Case (`200k`, 14b) | `FixedFull` | `GenericCur` | `GenericOpt` |
| --- | ---: | ---: | ---: |
| `cl=6 dim=3` | `3.97` | `5.69` (`+43.4%`) | `4.45` (`+12.2%`) |
| `cl=6 dim=4` | `4.47` | `6.24` (`+39.5%`) | `4.75` (`+6.3%`) |
| `cl=6 dim=6` | `5.86` | `7.16` (`+22.1%`) | `6.32` (`+7.8%`) |
| `cl=6 dim=7` | `6.32` | `7.64` (`+20.9%`) | `6.76` (`+6.9%`) |
| `cl=6 dim=8` | `6.94` | `8.41` (`+21.2%`) | `7.40` (`+6.7%`) |
| `cl=5 dim=8` | `6.50` | `7.62` (`+17.2%`) | `6.52` (`+0.3%`) |

`drc_wasm.wasm` sizes (`wasm32-unknown-unknown --release`, pre-`wasm-opt`,
`gzip -9`):
- `FixedFull` `3..=6` (base): `1,061,938 B` raw / `318,580 B` gzip
- `FixedFull` `3..=8`: `1,109,648 B` raw / `326,651 B` gzip (`+8,071 B` gzip)
- `NoConstAxis` `3..=8`: `1,058,647 B` raw / `320,493 B` gzip (`+1,913 B` gzip vs base)
- **`NoConstAxis` `3..=6` (kept on `wasm32`)**: **`1,036,678 B` raw (`-25,260 B`) / `315,274 B` gzip (`-3,306 B`)**
- `GenericOpt` `<=8` (no `const`): `1,002,782 B` raw / `306,844 B` gzip (`-11,736 B` gzip)

Conclusions:
- **SoA loses to AoS** on `200k` trees even without transpose cost: >85% of
  nodes are small (`3..15` points) and leaves, where AoS fits all components in
  1–4 adjacent L1 cache lines while SoA scatters each swap and leaf across
  `dim` `800 KB`-apart planes.
- **`GenericOpt` closes most of the fallback gap** without any `const`
  specialization (decode within `0.3–7.8%` for `dim=4..8`, `cl=5` encode
  within `10.2%`), while `cl=6` `best_axis` (`count_splits_fixed`) and fixed
  `[u32; DIM]` swaps still account for the remaining `~8–16%` encode gap.
- **Dropping `const AXIS` (`NoConstAxis`) wins both speed and size:** with
  `const DIM` already known, `p[axis]` is a single indexed load, and removing
  the 33-way `<DIM, AXIS>` code explosion cuts I-cache pressure (`-4.1..-5.8%`
  on `cl=6`, `-2.8%` on `cl=5 dim=8`, `-4.7%` on structured `dim=8`) and
  shrinks `drc-wasm` by `3.3 KB` gzip.

Verdict: **landed** (`NoConstAxis` kept; `SoA` and replacing `const DIM` with `GenericOpt` rejected).

## KD-Tree Medium Block Partition (32–127) And Leaf Bit-Encoder Batching

2026-12-17. Measured on top of `c5559b12` / `1730c847` (Windows, release
`lto = "fat"`, `codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`,
pinned to CPU core 0, 15 alternating rotated rounds per cell, streams
byte-identical). Two landed changes plus two rejected probes:

1. **Medium-node `BLOCK = 16` bitmask partition (`32..127` points):**
   `partition_fixed_medium` shares `partition_fixed_block<DIM, BLOCK, PROBE>`
   with `partition_fixed_large` (`BLOCK = 32`, `PROBE = 8`), using `BLOCK = 16`
   and a `4+4`-point transition probe (`MIN_MEDIUM_TRANSITIONS = 2` out of 6
   adjacent pairs) so structured clouds stay on `partition_fixed_scalar` while
   unpredictable `32..127` nodes avoid scalar branch misses. Earlier
   `LARGE_NODE = 64` and `2-pass 16..127` rejections in round 134 rested on
   Callgrind `Ir`; on CPU clocks, `BLOCK = 16` at `>= 32` beats both `>= 64`
   (`-4.2..-7.4%` vs `-1.9..-2.7%`) and `>= 48`.
2. **Leaf bit-encoder register batching (`DirectBitEncoder::batch`):** for
   `total_bits > 32` in `encode_leaf_fixed`, keeps `local_bits` and
   `num_local_bits` in locals across the leaf's 1–2 points instead of reloading
   from `self` on every component (`-1.8..-2.9%` on `cl=6` `dim=4..8`, `-6.2%`
   on `cl=5 dim=8`, neutral on `dim=3` where `total_bits <= 32`).

Raw KD-tree, `200k` 14-bit points (before unifying `partition_fixed_block`):

| Case (`200k`, 14b) | `c5559b12` | `LeafBatch` | `Leaf+Blk16@32p8` |
| --- | ---: | ---: | ---: |
| `cl=6 dim=3` rand | `11.55 ms` | `11.49 ms` (`-0.50%`) | **`10.84 ms` (`-6.12%`)** |
| `cl=6 dim=4` rand | `12.43 ms` | `12.20 ms` (`-1.84%`) | **`11.53 ms` (`-7.27%`)** |
| `cl=6 dim=6` rand | `13.77 ms` | `13.58 ms` (`-1.34%`) | **`12.91 ms` (`-6.21%`)** |
| `cl=6 dim=8` rand | `16.99 ms` | `16.51 ms` (`-2.82%`) | **`15.85 ms` (`-6.70%`)** |
| `cl=5 dim=3` rand | `10.43 ms` | `10.42 ms` (`-0.10%`) | **`9.82 ms` (`-5.86%`)** |
| `cl=5 dim=8` rand | `13.89 ms` | `13.09 ms` (`-5.71%`) | **`12.52 ms` (`-9.80%`)** |
| `cl=6 dim=4` struct | `15.48 ms` | `15.42 ms` (`-0.41%`) | **`15.42 ms` (`-0.44%`)** |
| `cl=6 dim=8` struct | `36.14 ms` | `35.94 ms` (`-0.54%`) | **`35.74 ms` (`-1.10%`)** |

`point_cloud_matrix` against stock C++ Draco 1.5.9 (final unified
`partition_fixed_block` + `DirectBitEncoder::batch`, pinned CPU 0, 24/24
kd-tree encode cells faster than `c5559b12`):
- `kd-tree @0`: `77.7 -> 75.7 us/1k` (`2.44x -> 2.51x`)
- `kd-tree @5`: `66.9 -> 64.3 us/1k` (`2.29x -> 2.40x`)
- `kd-tree @8`: `65.8 -> 63.7 us/1k` (`2.31x -> 2.38x`)

`drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `724,635 -> 730,318 B`
raw, `260,596 -> 262,523 B` gzip (`+1,927 B`).

Rejected probes:
- `BLOCK = 64` (`u64` masks in `partition_fixed_large`): `+1.77..+2.84%` slower
  across all random cases.
- Hoisting `as_chunks_mut::<DIM>()` and `axis_or`/`axis_and` to locals in
  `encode_walk_fixed` (`WalkSlice`): `-0.1..-0.9%` on `dim=4..8` but regressed
  `dim=3` by `+2.31%` (`cl=6`) and `+2.90%` (`cl=5`) from register pressure.

Verdict: **landed**.

## KD-Tree Small-Node U32 Bitmask Partition (12–31)

2026-12-17. Measured on top of `db2fd61f` / `bf9d0ecf` (Windows, release
`lto = "fat"`, `codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`,
pinned to CPU core 0, release harnesses, streams byte-identical).

Added `partition_fixed_small` for `12..31`-point nodes (`SMALL_NODE = 12`):
samples 6 increasing positions across the slice and falls back to
`partition_fixed_scalar` when transitions `< 2` (`MIN_SMALL_TRANSITIONS = 2`),
otherwise computes a single `u32` `ge_mask` across all `n < 32` points and
executes exact misplaced-element swaps in place via `split_at_mut(k)`.

- Isolated raw 200k 14-bit trees (`U32Gated12`, 15 rotated rounds): `-3.7..-5.5%`
  encode on `random` clouds, `-0.03..-0.05%` (flat) on `structured` clouds.
- `point_cloud_matrix` against stock C++ Draco 1.5.9 (CPU 0, 32/32 cells
  byte-identical):
  - `kd-tree @0`: `75.7 -> 73.8 us/1k` (`2.51x -> 2.58x`)
  - `kd-tree @5`: `64.3 -> 62.2 us/1k` (`2.40x -> 2.47x`)
  - `kd-tree @8`: `63.7 -> 61.8 us/1k` (`2.38x -> 2.45x`)
- `drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `730,318 -> 733,642 B`
  raw, `262,523 -> 263,489 B` gzip (`+966 B`).

Rejected probes:
- Ungated `U32Mask` (`8..31`, `12..31`, `16..31`) without transition probe:
  regressed `structured` clouds by `+1.0..+3.1%`.
- `U32Gated8` (`8..31` threshold): faster on `random` (`-4.8..-8.1%`) but
  regressed `structured` by `+0.37..+0.99%`.
- `U64Mask32` (`32..63` via single `u64` mask): slower than `BLOCK = 16`
  `partition_fixed_medium`.
- `CountSplits2x` (2x unrolled `count_splits_fixed`): regressed `dim=6` by
  `+5.09%` and `structured dim=8` by `+2.63%`.

Verdict: **landed**.

## Batched DirectBitDecoder Leaf Reads (total_bits > 32)

2026-12-17. Measured on top of `27ab9cd6` (Windows, release `lto = "fat"`,
`codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`, pinned to CPU
core 0, release harnesses, decoded outputs identical).

Added `DirectBitDecoder::batch_read` (`DirectBitReadBatch`) and switched the
`total_bits > 32` loop in `decode_leaf_fixed` to read component bitfields
while keeping the slice pointer, word index (`pos`), and bit offset (`used`)
in local registers instead of reloading `self` per component. Leaves with
`total_bits <= 32` continue to take `decode_leaf_rotated_32`.

- Isolated raw 200k 14-bit trees: `-3.2..-6.7%` decode across `dim = 4..8`.
- `point_cloud_matrix` against stock C++ Draco 1.5.9 (CPU 0, 32/32 cells
  identical; 200k `pos+rgb` `dim = 6` hits `total_bits > 32` leaves while 3D
  `position` uses `decode_leaf_rotated_32`):
  - `surface pos+rgb 200k` `@0/5/8`: `8.31/9.08/9.03 -> 8.13/8.88/8.65 ms`
  - `volume pos+rgb 200k` `@0/5/8`: `6.65/7.49/7.43 -> 6.47/7.32/7.12 ms`
- `drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `733,642 -> 733,460 B`
  raw, `263,489 -> 263,404 B` gzip (`-85 B`).

Verdict: **landed**.

## Inline Folded Number Coding In KD-Tree Internal Walks

2026-12-17. Measured on top of `4d5a563e` (Windows, release `lto = "fat"`,
`codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`, pinned to CPU
core 0, release harnesses, bitstreams and decoded outputs byte-identical).

Matched `NumbersEncoder::Folded(f)` in `encode_walk_fixed` and
`NumbersDecoder::Folded(f)` in `decode_walk_fixed` and `decode_walk_generic`
directly on every internal node instead of routing through the cold
`encode_number` / `decode_number` enum helpers (`rABS` / non-folded fallback
stays unchanged).

- Isolated raw 200k 14-bit trees: `-1.0..-2.6%` encode (`-1.6..-3.1%` on
  `structured`), and combined with `DirectBitDecoder::batch_read` `-2.62..-9.47%`
  decode (`random cl=6 dim=3..8`).
- `point_cloud_matrix` against stock C++ Draco 1.5.9 (CPU 0, 32/32 cells
  byte-identical):
  - `kd-tree @0` decode: `25.7 -> 24.0 us/1k` (`2.29x -> 2.43x`), encode `74.2 -> 73.3 us/1k` (`2.58x`)
  - `kd-tree @5` decode: `26.7 -> 24.5 us/1k` (`2.34x -> 2.65x`), encode `62.7 -> 61.3 us/1k` (`2.47x`)
  - `kd-tree @8` decode: `25.8 -> 25.5 us/1k` (`2.30x -> 2.31x`), encode `62.0 -> 62.1 us/1k` (`2.43x`)
- `drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `733,460 -> 735,262 B`
  raw, `263,404 -> 263,986 B` gzip (`+582 B`).

Null probe:
- `shallowest_axis_fixed` (specializing `shallowest_axis` per `DIM`): measured
  `-0.01..-0.59%`, within run noise; left out.

Verdict: **landed**.

### Follow-up: per-commit cells under `perf stat` (rounds 150-152)

Re-measured on WSL (`perf stat`, `taskset -c 2`, 200k random 14-bit points,
four builds `bf9d0ecf` / `27ab9cd6` / `4d5a563e` / `1dea9ef3` in four rotated
orders; encode streams FNV-identical across all four). Median of 4 rounds,
cycles, with instructions after the slash; each commit is the control for the
other two, since the partition is encode-only and the leaf batch decode-only:

| Cell | `27ab9cd6` small partition | `4d5a563e` leaf batch | `1dea9ef3` inline Folded | All three |
| --- | ---: | ---: | ---: | ---: |
| enc dim 3 cl 6 | `-3.3%` / `+1.8%` | `-1.3%` / `0.0%` | `-0.5%` / `-2.8%` | `-5.1%` |
| enc dim 8 cl 6 | `-3.9%` / `+1.5%` | `-1.0%` / `0.0%` | `-0.2%` / `-1.2%` | `-5.0%` |
| dec dim 3 cl 6 | `-1.1%` / `+0.2%` | **`+1.4%`** / `+0.1%` | `-6.1%` / `-6.1%` | `-5.7%` |
| dec dim 4 cl 6 | `-0.5%` / `+0.3%` | `-3.2%` / `-5.3%` | `-2.8%` / `-4.6%` | `-6.4%` |
| dec dim 6 cl 6 | `-1.0%` / `+0.2%` | `-1.4%` / `-6.3%` | `-3.7%` / `-3.9%` | `-6.1%` |
| dec dim 8 cl 6 | `+0.5%` / `+0.1%` | `-5.2%` / `-6.6%` | **`+3.1%`** / `-2.6%` | `-1.8%` |

Two cells lose cycles while their instruction count falls or holds: the leaf
batch on dim 3 decode (`+1.4..+1.9%`, where no leaf is wider than 32 bits and
the batch path does not run) and the inline `Folded` path on dim 8 decode
(`+2.8..+3.2%` across the rounds, at `-2.6%` instructions). Both have the shape
of the code-placement effect in round 135's follow-up rather than added work,
and each is outweighed by its neighbours in the combined column, so both
commits stay. The encode gain of the inline `Folded` path measures smaller
here than on Windows (`-0.2..-1.3%` against `-1.0..-2.6%`), and the
`point_cloud_matrix` row above already shows `kd-tree @8` decode barely moving.

## One Window Helper For DirectBitDecoder Reads

2026-12-17. Measured on top of `1dea9ef3` (WSL, `perf stat`, `taskset -c 2`,
200k random 14-bit points, base and candidate in alternating order over 4
rounds, `draco-core` tests green on both).

`DirectBitDecoder` loads a left-aligned `u64` window of the next bits in three
places with the same `match` on the remaining words: `peek_window_64`,
`decode_leaf_rotated_32` and `DirectBitReadBatch::read_bits` (round 151). The
round tried one free `window_64(bits, pos, used, width) -> Option<u64>` for all
of them.

| Cell | A: all three share it | B: `rotated_32` keeps its own |
| --- | ---: | ---: |
| dec dim 3 cl 5 | `+0.5%` / `+1.2%` | `+1.3%` / `+1.2%` |
| dec dim 3 cl 6 | `+1.4%` / `+0.9%` | `+2.3%` / `+0.9%` |
| dec dim 4 cl 6 | `+1.0%` / `+0.5%` | `+1.5%` / `+0.5%` |
| dec dim 6 cl 6 | `+1.7%` / `+1.3%` | `+0.5%` / `+1.3%` |
| dec dim 8 cl 6 | `-3.3%` / `+0.1%` | `-4.3%` / `+0.1%` |
| enc dim 3 cl 6 (control) | `0.0%` / `0.0%` | `+0.7%` / `0.0%` |
| enc dim 8 cl 6 (control) | `-0.7%` / `0.0%` | `-0.1%` / `0.0%` |

Cycles, then instructions, median of the 4 rounds. B costs what A costs, so the
added instructions come from `read_bits` itself: returning the window through an
`Option` compiles worse than its own `match` that returns `false` from inside
the arm. The dim 8 drop moves cycles at flat instructions, the same placement
effect as in round 152's follow-up, and is not a reason to take the helper.

Verdict: **rejected**. The three loads stay written out. Both variants are on
`probe/direct-bit-window-helper`.

## Constant-Axis Short-Circuit Via 8-Point Probe In best_axis_fixed

2026-12-17. Measured on top of `1dea9ef3` / `1342b57c` (Windows, release
`lto = "fat"`, `codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`,
pinned to CPU core 0, release harnesses, bitstreams byte-identical).

When `first_const == Some(fc)` (e.g. upper zero bit-planes of 8-bit color
attributes in `pos+rgb` clouds), any active axis `i < fc` can beat `fc` only if
it is locally constant (`dev == size`). Instead of unconditionally scanning up
to `200,000` points with `count_splits_fixed`, `best_axis_fixed` checks 8
spread indices `[0, 1, n / 4, n / 2 - 1, n / 2, (3 * n) / 4, n - 2, n - 1]`:
if every active axis `< fc` has both `< split[i]` and `>= split[i]` among those
8 points, `fc` wins in `O(1)` time; otherwise it falls back to the branchless
`count_splits_fixed` (or single-axis `c0` loop when `fc == 1`).

- Isolated `200k` 14-bit (`kdtree_probe2`, 15 rounds): `volume pos+rgb @0`
  `15.70 -> 14.63 ms` (`-6.8%`), `surface pos @0` `13.82 -> 13.60 ms`,
  `surface pos+rgb @0` `17.73 -> 17.74 ms`.
- `point_cloud_matrix` against stock C++ Draco 1.5.9 (CPU 0, 32/32 cells
  byte-identical):
  - `kd-tree @0` encode: `73.3 -> 72.4 us/1k` (`2.58x -> 2.71x`), with
    `pos+rgb @0` moving `2.65–2.81x -> 2.88–3.08x`.
- `drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `735,262 -> 736,645 B`
  raw, `263,986 -> 264,428 B` gzip (`+442 B`).

Rejected alternative:
- Full-node branchy early exit over all points (`if p[i] < split[i]` per point):
  `volume pos+rgb @0` reached `14.54 ms`, but broke auto-vectorization and
  branch prediction on ordered `surface` clouds (`surface pos+rgb @0` regressed
  `+16%`, `17.73 -> 20.56 ms`).

Verdict: **landed**.

## 64-Bit Leaf Rotation Decode And ≤64-Bit Batched Leaf Encode

2026-12-17. Measured on top of `b8659c56` (Windows, release `lto = "fat"`,
`codegen-units = 1`, `unsafe_code = "forbid"` in `draco-core`, pinned to CPU
core 0, release harnesses, bitstreams and decoded outputs byte-identical).

1. **`DirectBitDecoder::decode_leaf_rotated_64` (unified via `decode_leaf_rotated_with<DIM, WIDE>`):**
   extends the precomputed `(shifts, masks)` 64-bit window decoder from
   `total_bits <= 32` to `33..=64` (loading 2 or 3 `u32` words once per leaf
   point instead of calling `DirectBitReadBatch::read_bits` per component).
2. **`encode_leaf_fixed` (`total_bits <= 64`):** unifies `<= 32` and `33..=64`
   leaves inside `remaining_bits_encoder.batch(...)` without `if nb != 0`,
   writing `33..=64`-bit points in two `encode_bits` calls (`32` high bits +
   `total_bits - 32` low bits).

- Isolated `200k` 14-bit (`kdtree_probe2`, 15 rounds vs `1dea9ef3`, combined with
  `b8659c56`): `volume pos+rgb @0/5/8` decode `6.68/7.36/7.61 -> 6.16/7.01/7.22 ms`
  (`-4.7..-7.7%`), `surface pos+rgb @5/8` decode `-2.5..-2.6%`, `pos+rgb @5/8`
  encode `-4.7..-6.1%`, `struct dim=8 cl=6` encode `-5.4%` / decode `-9.0%`.
- `point_cloud_matrix` against stock C++ Draco 1.5.9 (CPU 0, 32/32 cells
  byte-identical):
  - `kd-tree @0`: encode `72.4 -> 68.6 us/1k` (`2.71x -> 2.83x`), decode `24.8 -> 24.0 us/1k` (`2.40x -> 2.48x`)
  - `kd-tree @5`: encode `64.7 -> 61.2 us/1k` (`2.50x -> 2.57x`), decode `25.3 -> 24.7 us/1k` (`2.54x -> 2.68x`)
  - `kd-tree @8`: encode `63.6 -> 61.4 us/1k` (`2.43x -> 2.51x`), decode `25.8 -> 25.4 us/1k` (`2.31x -> 2.37x`)
- `drc-wasm` (`wasm-opt version_133`, `web/wasm-sizes.md`): `736,645 -> 740,394 B`
  raw, `264,428 -> 264,900 B` gzip (`+472 B`).

Rejected variant:
- Serial shift-chain extraction (`acc <<= nb`) without `(shifts, masks)`
  tables in `decode_leaf_rotated_64`: created a loop-carried dependency chain
  per component (`struct dim=8` decode `6.195 ms` vs `5.916 ms` with tables;
  `rand dim=6 cl=2` `5.892 ms` vs `5.522 ms`).

Verdict: **landed**.

### Follow-up: rounds 154-155 on random 14-bit clouds

Re-measured on WSL (`perf stat`, `taskset -c 2`, 200k random 14-bit points,
builds `1342b57c` / `b8659c56` / `7d4365d9` in four rotated orders; encode
streams FNV-identical across the three). Median of 4 rounds, cycles, with
instructions after the slash:

| Cell (total point width) | `b8659c56` probe | `7d4365d9` 64-bit leaves |
| --- | ---: | ---: |
| enc dim 3 cl 6 | `+0.6%` / `+2.3%` | `-0.8%` / `-0.5%` |
| enc dim 8 cl 6 | `-0.3%` / `+0.2%` | `+0.3%` / `+0.1%` |
| dec dim 3 cl 6 (42 bits) | `-0.7%` / `+0.3%` | **`+1.7%`** / `+1.2%` |
| dec dim 4 cl 6 (56 bits) | `+0.2%` / `0.0%` | `-0.4%` / **`-11.5%`** |
| dec dim 6 cl 6 (84 bits) | `0.0%` / `0.0%` | `+2.2%` / `+0.2%` |
| dec dim 8 cl 6 (112 bits) | `-0.5%` / `0.0%` | `-3.2%` / `+0.4%` |

A random cloud has no constant axis, so round 154's probe has nothing to
short-circuit here and moves no cell; its gain is on the structured clouds
`point_cloud_matrix` measures. Round 155's decode path reaches only leaves of
33-64 remaining bits after ~17-18 tree splits: at 14 bits per axis on 200k
points, dim 3 leaves drop below 32 bits (`decode_leaf_rotated_32`, no win) and
dim 4 leaves land in 33-64 bits (`decode_leaf_rotated_64`, 11.5% fewer
instructions for no cycles). The dim 6 and dim 8 cells stay above 64 bits per
leaf and move by placement alone. The `pos+rgb` decode gain the round reports
comes from clouds whose leaves fit 64 bits, which this bench does not build; it
is not reproduced here, and not contradicted.

## KD-Tree Float Attribute Lookup

On one point with 8192 scalar Float32 attributes, the per-attribute search
introduced in `9f3be57b` made decode quadratic. Portable decode pushes one
layout per ID in order, so the transform can check that ID at the same index.
The growth test compares 4096 and 16384 attributes with input setup untimed.

Windows x64, rustc 1.100, opt-probe release profile, CPU 0. Four paired
process runs (AB, BA, BA, AB), each taking the median of nine public decodes
including output drop. At 8192 attributes the median went from 8.67 ms
at `1f1edbd6` to 1.23 ms with indexed lookup (-85 to -87% per pair).
At 64 attributes it went from 9.75 to 9.20 us (-3 to -7%).

## KD-Tree Constant Runs

Against `463bbcac`, copy a constant point once and double the initialized
prefix up to the exact run length. Both walks keep the fallible reservation.
On 65536 Uint32 XYZ points sampled from the eight corners of a unit cube,
median public decode fell from 378 to 336 us (-10 to -13% across pairs).
The 12-bit control moved -2 to +3%. Encoded and decoded hashes matched.

Windows x64, rustc 1.100, opt-probe release profile, CPU 0, AB/BA/BA/AB.
Each process took the median of seven batches, 500000 / (points + 64)
calls per batch including output drop. Forced KD-tree at speed 0.

## KD-Tree Full Row Unpacking

Against `c01d79f5`, reuse the validated source and destination lengths
to unpack consecutive unsigned components in a single loop when the
attribute spans the full point. Same public benchmark and paired order
as the constant run round. For 65536 XYZ points the median decode time
fell from 379 to 257 us at one bit (-29 to -36%) and from 1.36 to
1.28 ms at 12 bits (-4 to -10%). The scalar control ranged from -6 to
+5%. All ten pairs of encoded and decoded hashes matched.

## Empty Folded Plane Pairs

At speed 0 even a single point flushes every folded plane. For two
empty planes on 2.2+ emit the same six bytes as the scalar writer
without estimating entropy or constructing reciprocal steps. The test
compares both writers for versions 2.1, 2.2 and 2.3.

Same paired public benchmark as the constant run round, against
`401f88d1`. One XYZ point took 2.00 to 0.88 us (-55 to -59%), 16 took
2.39 to 1.43 us (-38 to -43%). At 65536 points with 12-bit coordinates
the change was -2 to 0%. All encoded and decoded hashes matched.

## KD-Tree Full Row Packing

The encoder can also walk the scalars of an unsigned dense identity
attribute directly when it covers the entire point. Against `20946b2f`,
using the same paired public benchmark as the constant run round, median
encode for 65536 XYZ points fell from 505 to 439 us at one bit (-11 to
-14%) and from 3.65 to 3.53 ms at 12 bits (-2 to -8%). The 4096-point
scalar control moved -1 to 0%. All encoded and decoded hashes matched.

The 4096-point one-bit encode is sensitive to run order. Relative to
`draco-core-v2.6.0` it took 7-16% longer after the zero-bit case in the
ten-case sweep. In a separate process running widths 1, 0, 2, 1 at
4096 points, it took 13-19% less time first and 35-37% less time last.
The sign does not hold across workloads. Keep both orders for diagnosis.

## Windows Heap State In KD-Tree Timings

The order effect above comes from the cost of committing and touching
pages again. The timed public encode clones 4096 Uint32 XYZ points (48 KiB)
and packs them into a second 48 KiB allocation. In a separate Windows x64
probe, `VirtualQuery` on the middle page of the clone showed `MEM_COMMIT`
while live and `MEM_RESERVE` immediately after drop. Later the page stayed
committed after drop. In one early call the clone incurred 12 page faults
and encode incurred 13. Repeating the same input reduced both counts to zero.

The control allocates, fills and drops two simultaneous 48 KiB buffers
16,384 times before calling the codec. In a memory-only run, the first
840 pairs averaged 27.6 us and 24 faults per pair. By the twelfth batch
they averaged 0.7 us and less than one fault. No tree traversal was involved.

Full matrix, 4096 one-bit XYZ points after the zero-bit case. A separate
build read the process page fault count around each batch with
`K32GetProcessMemoryInfo`. Counts below are integer faults per encode.

| Heap before matrix | 2.6.0 time | 2.6.0 faults | ad4c7cfe time | ad4c7cfe faults | Paired time change |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh process | 35.84 us | 8 | 43.16 us | 23 | +13 to +25% |
| Memory-only warm-up | 25.08 us | 0 | 16.14 us | 0 | -35 to -38% |

Rustc 1.100, CPU 0, release profile, four pairs of fresh processes
(AB, BA, BA, AB), median of seven batches of 120 calls per process,
then median across processes. Hashes matched. Without counters the
same comparison gave +16 to +36% and -37 to -39%. The exact fault
counts depend on heap history. Keep the unprimed measurement for callers
that pay this cost. The warm run isolates throughput for this buffer size.

Build `cargo build --release --manifest-path tools/opt-probe/Cargo.toml --example kd_tree_edges`.
Run the binary in separate processes with and without `--warm-heap`.
Add `--order` to both runs to put the same one-bit case first and last.

## Reusing Packed KD-Tree Points

With reuse enabled, `PointCloudEncoder` keeps the permuted `PointDVector`
after a successful 2.3 KD-tree encode if its capacity fits the byte limit.
The next transform writes all columns again. A new
layout can use the same allocation if its scalar count fits. The cost is
four bytes per scalar at the high water mark (48 KiB for 4096 XYZ points).
`set_scratch_capacity_limit(bytes)` defaults to zero. The benchmark's
`--reuse` mode selects `usize::MAX` to reproduce this round.
`release_spare_storage()` frees the buffer without changing the limit.

Compared with `4015d6d1` on Windows x64, rustc 1.100, CPU 0, release
profile. Both builds ran `kd_tree_edges --reuse`, assigning one input per
case outside the clock and creating a fresh output buffer per call. Four
process pairs (AB, BA, BA, AB), each taking the median of seven batches
of 500000 / (points + 64) calls. All stream and decoded hashes matched.

| Uint32 XYZ, speed 0 | Before | Reuse | Paired encode change |
| --- | ---: | ---: | ---: |
| 4096 one-bit, first in `--order` | 29.25 us | 14.58 us | -48 to -56% |
| Same input, last in `--order` | 14.97 us | 14.40 us | -3 to -5% |
| 4096 one-bit, `--warm-heap` | 14.84 us | 14.38 us | -3 to -6% |
| 65536 one-bit, `--warm-heap` | 226.04 us | 210.55 us | -4 to -10% |
| 65536 12-bit, `--warm-heap` | 3.34 ms | 3.34 ms | -2 to +2% |

The first row still measures repeated calls after setup. A separate
counter run saw 12 page faults per encode there before reuse and zero
after. Heap history also affected the interleaved decoder, whose last
one-bit case in `--order` took 2.4 us before and 3.3 us after. Decoder
code was unchanged. With a fresh encoder per call and `--warm-heap`,
4096 one-bit encode ranged from -9 to +2%.

## Bounded Corner Walks

Windows x64, rustc 1.100, CPU 0. Compare clean source snapshots of
`2dc16d05` and `aa121da4` using the same `corner_walks` example from
`9e9a74c6` on both sides. Build from the repository root with
`cargo build --release --manifest-path tools/opt-probe/Cargo.toml --example corner_walks`.
Each binary encodes its input once per case with 10-bit quantization,
checks the face count on five warm-up decodes and reports the median of
51 timed decodes. Encoded byte hashes matched across all builds.

Each series starts with an untimed run of each binary, followed by
AB/BA/BA/AB twice. Cells give the median paired change in decode time
and the full range in percent. Positive values mean slower.

| Input | First eight pairs | Second eight pairs |
| --- | ---: | ---: |
| Bunny s7 | +0.51 [-3.20, +1.32] | -0.33 [-5.53, +4.38] |
| Bunny s0 | -0.47 [-1.80, +0.21] | -0.37 [-7.69, +1.26] |
| Bunny s10, sequential control | +0.25 [-0.36, +1.90] | +0.02 [-6.07, +2.00] |
| 8192 disconnected tetrahedra s7 | +1.57 [+0.86, +29.81] | +1.15 [-11.45, +3.32] |
| 8192-triangle fan s7 | -1.77 [-4.99, +1.39] | -1.56 [-10.27, +5.73] |

The intermediate build `47d58517` cost +2.72% [+1.31, +3.12] on Bunny
s0 over eight pairs with the same baseline and a +0.05% sequential
control. The final build moves fan error construction out of line and
lets the single R/L attachment validate its own two slots once. Both
changes affect code layout, so the timings cannot assign the earlier
difference to a particular check. The tetrahedra exercise one start-face
decision per four faces. Both series suggest a small cost there.
These runs measure whole-mesh decoding on one desktop CPU. They do not
isolate legacy prediction, encoding or embedded hardware.

## glTF Batch Compression Allocations

2026-12-23, AMD Ryzen AI 7 350, Windows x64, Rust 1.100.0, debug tests
with default features. The reference is the single-primitive loop at
`da0552c2`. The candidate stages the streams, writes to the document in
request order and validates the complete result before committing it.
This is a local API experiment.

The fixture in `transform_peak_memory` uses 32 triangle primitives sharing
one POSITION accessor. Each row measures the entire selection. Allocation
calls include reallocations at their new size. Peak counts a moving
reallocation with both blocks live. Output counts resolved buffer bytes.

| Mode | Path | Calls | Requested bytes | Peak bytes | Output bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| DracoOnly | reference | 48,281 | 12,322,177 | 211,303 | 2,302 |
| DracoOnly | candidate singles | 48,249 | 12,319,937 | 210,657 | 2,302 |
| DracoOnly | candidate batch | 6,063 | 765,235 | 140,076 | 2,302 |
| Fallback | reference | 50,798 | 7,354,123 | 294,472 | 3,812 |
| Fallback | candidate singles | 50,766 | 7,351,883 | 294,472 | 3,812 |
| Fallback | candidate batch | 7,424 | 550,708 | 227,059 | 3,812 |

Temporary counters at the rollback clone, document validation and successful
compaction recorded 32 clones for the loop and one for the batch. The loop
made zero full document validations on this fixture. The batch added one
final validation. DracoOnly built 32 compacted buffers totalling 39,192
bytes in the loop and one of 2,302 bytes in the batch. Fallback never
compacted. The eight-primitive control also went from eight clones to one.

Run `cargo test -p draco-gltf --test transform_peak_memory -- --nocapture`
in the crates workspace for the candidate's allocation comparison.
The regression test checks relative calls and bytes. These counts depend
on the allocator and build. Decoded morph fallbacks and splats can raise
peak memory on other scenes. Corpus timings remain unmeasured.

## glTF Batch Peak Memory

2026-12-23, AMD Ryzen AI 7 350, Windows x64, Rust 1.100.0, debug tests.
From the crates workspace set `DRACO_GLTF_BATCH_PEAK=1` and run
`cargo test -p draco-gltf --features test --test transform_peak_memory -- --nocapture --test-threads=1`.

The single-test System allocator counts successful requests during compression,
excluding input preparation and result comparison. Both paths keep reports.
Peak is the maximum additional live layout size above the starting heap.
Requested bytes count each reallocation at its full new size. Each MEM row
also records a conservative peak with both layouts live during reallocation,
signed final live change, call count and resolved output size. These are
allocator measurements only. RSS and elapsed time were not measured.

Both paths below use exact padded output reservation. The first six rows
cover unmodified sample models. The rest repeat primitives sharing accessors.
The larger splat repeats 64 source rows up to 2048 points per primitive.
The larger morph has 512 distinct triangles per primitive.

| Scene | N | Mode | Loop peak | Batch peak | Loop requested | Batch requested |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| AnisotropyStrengthTest | 50 | DracoOnly | 5858184 | 5605596 | 213521578 | 63671839 |
| AnisotropyStrengthTest | 50 | Fallback | 8856485 | 8354444 | 140208379 | 97271016 |
| TransmissionThinwallTestGrid | 14 | DracoOnly | 1295660 | 624800 | 31856139 | 14508151 |
| TransmissionThinwallTestGrid | 14 | Fallback | 1227049 | 785129 | 22264402 | 16839403 |
| TransmissionOrderTest | 10 | DracoOnly | 8439265 | 8407040 | 47384348 | 35370271 |
| TransmissionOrderTest | 10 | Fallback | 8439265 | 8407040 | 52138229 | 49371942 |
| shared | 32 | DracoOnly | 192983 | 126958 | 12258278 | 762658 |
| shared | 32 | Fallback | 258530 | 194936 | 7357014 | 559295 |
| shared | 256 | DracoOnly | 1547549 | 1006172 | 714992224 | 6038628 |
| shared | 256 | Fallback | 2076770 | 1551324 | 437187413 | 4440948 |
| morph-copies | 32 | DracoOnly | 413932 | 310879 | 30551027 | 1986984 |
| morph-copies | 32 | Fallback | 521125 | 434593 | 16807348 | 1454455 |
| morph-copies | 256 | DracoOnly | 3239431 | 2393769 | 1680002704 | 15626048 |
| morph-copies | 256 | Fallback | 4157779 | 3397514 | 919395437 | 11455734 |
| splat-copies | 32 | DracoOnly | 2393873 | 2029389 | 112733755 | 13820773 |
| splat-copies | 128 | DracoOnly | 9560906 | 8113504 | 1620742860 | 55186379 |
| splat-2048 | 32 | DracoOnly | 32832429 | 31997116 | 542635322 | 196922921 |
| morph-1536 | 32 | DracoOnly | 1592648 | 1535597 | 38272481 | 14131694 |
| morph-1536 | 32 | Fallback | 2180971 | 2070195 | 22584217 | 14919965 |

All nine single-primitive controls had identical peaks (Box, CesiumMan,
AnimatedMorphCube, tiny-splat and a synthetic triangle across supported modes).
All 28 successes matched serialized JSON and every resolved buffer across
both paths and a second batch. All 19 multi-primitive cases restored the
input on a scene validation error. Four splat Fallback cases and two
duplicate-vertex morph cases were rejected by both paths as expected.

At `a82d2b97`, the 32 large splats peaked at 63769515 bytes in the loop
and 62938851 in the batch. Exact reservation and deferring splat decoding
alone gave 32832429 and 32943304 respectively. Reading one cloud at a time
from the final views after releasing staged streams removed that small
regression. The final conservative peaks were 32922541 and 32083476.

Discarding the redundant JSON tree cut the retained increase for 256 morph
copies in Fallback from 2960190 to 1590078 bytes, still 22944 above the
loop. Editing again rebuilds the tree. Encoded streams and decoded morph
fallbacks can still accumulate. Output limits do not cap peak memory.
The largest unmodified scene here had 50 primitives.

## The Grid Decode Harness, Alternated Too

2026-12-26, Windows 11, Ryzen AI 7 350 pinned to CPU 0, on AC power, stock C++
Draco 1.5.9 Release (MSVC 19.44), `rustc 1.100.0`. The decoder is the same
throughout (draco-core 2.7.1). Only the harness changes, in `af0a9bb8`.

`PERFORMANCE.md` listed one cell without a lead over C++: the 20x20 grid (722
faces) decoded at speed 0, `0.98x`. `bench_decode_cpp_vs_rust` was the one C++
comparison that
[Alternating Batched Rounds](#alternating-batched-rounds-in-the-perf-suite-harnesses)
had left out. It ran every Rust batch of a cell before any C++ batch, and that
cell was the first in the process.

Old and new harness, six alternating pairs of runs, 20x20 at speed 0, C++/Rust
microseconds:

| Run | Old | New |
| --- | ---: | ---: |
| 1 | `78.0 / 74.0`, `1.05x` | `87.6 / 71.6`, `1.24x` |
| 2 | `80.4 / 76.8`, `1.05x` | `89.0 / 70.6`, `1.29x` |
| 3 | `77.3 / 76.2`, `1.02x` | `93.9 / 76.8`, `1.21x` |
| 4 | `75.1 / 77.9`, `0.96x` | `88.1 / 69.8`, `1.29x` |
| 5 | `77.5 / 79.6`, `0.97x` | `89.2 / 69.8`, `1.29x` |
| 6 | `75.2 / 76.0`, `0.99x` | `90.8 / 71.4`, `1.30x` |

To separate the mesh from its position, the old harness then ran with the 20x20
grid listed twice. Same stream, same code, six runs:

| 20x20 at speed 0, old harness | C++ us | Rust us | C++/Rust |
| --- | ---: | ---: | ---: |
| first cell in the process | `72.6-80.2` | `71.2-82.3` | `0.93-1.02x` |
| same cell again | `66.5-71.6` | `53.6-56.2` | `1.18-1.32x` |

So the `0.98x` came from being timed first, not from the mesh. On a cloud Xeon
under Linux the old harness already read `1.16-1.18x` for this cell.

**Still open:** the first cell of the new harness is slower on both sides than
the repeated cell above, about `89 / 71` us against `67 / 54`. The ratio agrees,
the absolute times do not, and the cause was not looked for.
[Windows Heap State](#windows-heap-state-in-kd-tree-timings) describes a similar
effect. Do not quote this cell's microseconds.

Verdict: **landed**, harness only. No decoder change.

## Real Models From One Source Stream

2026-12-26, the harness only. After
[the grid](#the-grid-decode-harness-alternated-too), every other comparison
with C++ was read for the same kind of bias, in either direction. The seeded
sweep, `model_matrix`, the point clouds, the large sequential meshes, grid
encode and the encode/decode matrix alternate their rounds and give both sides
the same input. `bench_real_models` alternated too, but its inputs differed:

- C++ re-encoded the stream the port had just written, while the port encoded
  the original mesh. That stream is already in the coder's own order, which is
  easier on the caches: C++ encoded the Bunny up to 27% faster from it. This
  understated the port.
- The port quantized attribute 0 and C++ quantized POSITION. In `car.drc`
  attribute 0 is the normal, so the port left the positions alone. This
  overstated the port at speeds 0 and 1. `model_matrix` had the same defect
  fixed earlier.

Both sides now start from one source stream and quantize POSITION by name, and
the harness fails when the two outputs differ in size. Same laptop as the
published table, three runs, C++/Rust encode at the median:

| Model | Speed | 2026-12-22 | One source |
| --- | ---: | ---: | ---: |
| car | 0 | `3.15x` | `1.84x` |
| car | 1 | `3.88x` | `1.90x` |
| Stanford bunny | 4 | `1.28x` | `1.61x` |
| bunny (drc) | 4 | `1.54x` | `2.09x` |

The build timed here also has the symbol tables of the round below. These models
have too many faces for them to explain the difference, but the two were not
timed apart on the laptop.

Verdict: **landed**, harness only.

## Symbol Tables Over The Symbols That Occur

2026-12-26. The same audit alternated `bench_decode_real_files` and
found a real loss: a 244-face sphere decoded at `0.77-0.83x` of C++ at speeds
1-10. No harness covered meshes that small, so a sweep over 8-4802 faces and
8-16 bits followed. Decode was the smaller problem. The port encoded 8 faces at
16 bits at `0.36-0.40x`, 32 faces at `0.41-0.50x`, and 98 faces at
`0.54-0.80x`.

The cause is an alphabet far wider than the mesh. At 16 bits a few hundred
values draw on 2^16 symbols, and the raw coder made several passes over all of
them: histogram, entropy, probabilities, sort, twenty bytes of reciprocal per
symbol, table scan. The decoder zeroed, summed and scanned its table likewise.

Both sides now work on a list of the symbols that occur. Where the alphabet is
wide for the number of values, the encoder sorts the values to count them;
otherwise it keeps the histogram. It finds a symbol's step through one small
table of positions. The decoder leaves the unused symbols out of its tables
where the alphabet is large, and maps the decoded positions back. Where the
limits lie is [the next round](#what-the-symbol-table-thresholds-rest-on). The
bytes are unchanged.

Cloud Xeon, Linux, before and after, C++/Rust encode over speeds 0-10, taken
before those limits were settled:

| Faces | Bits | Before | After |
| ---: | ---: | ---: | ---: |
| 8 | 14 | `0.47-0.52x` | `2.76-4.16x` |
| 8 | 16 | `0.36-0.40x` | `6.71-11.99x` |
| 32 | 16 | `0.41-0.50x` | `3.51-7.78x` |
| 98 | 16 | `0.54-0.80x` | `2.36-4.81x` |

Grids of 4802, 33282 and 178802 faces did not get slower at 11 and 14 bits. At
18 bits most cells improved, the 4802-face encode at speed 5 from `1.07x` to
`3.60x`. The laptop figures are in
[`PERFORMANCE.md`](PERFORMANCE.md#small-meshes-quantization-and-speed), measured
by the new `small_mesh_matrix`.

Verdict: **landed**.

## What The Symbol Table Thresholds Rest On

2026-12-27. Which form of a table is faster depends on how wide the alphabet is
for the values that draw on it. The candidates: count by sorting from 4 symbols
of the alphabet a value below 1,000 values and from 8 above; find the encoder's
steps by a binary search under the same rule, or through a table of positions
always; leave unused symbols out of the decoder's tables from 8 symbols of the
alphabet to one that occurs, or from 4,096 symbols; reserve room for 512 symbols
in the decoder.

One binary with a switch for each choice timed both forms on every input: 248
generated streams of 30 to 60,000 values, and 161 taken from encodes of eleven
wavy grids, `car.drc` and `lamp_cpp_std.drc`. Once on a cloud Xeon, four times each on the laptop
in Windows and in WSL, medians. A rule is judged by the time it takes over
always picking the faster form, as a geometric mean over the 161 streams.

| Rule | Cloud | Windows | WSL |
| --- | ---: | ---: | ---: |
| Counting: 4 below 1,000 values, 8 above | `0.3%` | `1.4%` | `0.2%` |
| Counting: 8 everywhere | `0.9%` | `1.8%` | `0.5%` |
| Counting: 4 everywhere | `2.1%` | `0.7%` | `2.0%` |
| Counting: half of log2 of the values | `0.2%` | `1.3%` | `0.2%` |
| Encoder steps: binary search from the same 4 and 8 | `3.4%` | `3.5%` | `7.7%` |
| Decoder tables: 8 to one that occurs | `2.3%` | `2.2%` | `2.9%` |
| Decoder tables: from 4,096 symbols, half of them unused | `0.4%` | `0.3%` | `0.6%` |

**Counting takes 4, 8 and 1,000.** With 8 for small meshes too, 98 faces at 11
bits encoded at `0.71-0.77x` of C++ in some laptop runs. Where sorting overtakes a table of counters
does move with the number of values: 3 to 6 symbols a value up to 300 values, 9
to 17 around 1,000. A smooth rule ties on these streams and loses on the
generated ones, `4.3-5.6%` against `1.7-3.0%`. The worst choices left are on
Windows with alphabets of 2^16 and more, where the counters cost up to `2.8`
times the sort on these streams; a rule that sorts there costs Linux the same.

**The steps want another table, not another number.** The binary search loses to
the full table up to 10 to 90 symbols a value at 100 to 3,000 values, depending
on the system. A table of 4-byte positions into the
steps of the symbols that occur beats both: `0.94` of the faster of the two on
the real streams in the cloud and `0.87` on the generated ones. It loses `24%`
at worst, on a million evenly spread values of 2^16. So the encoder makes no
choice there.

**For the decoder a ratio is the wrong question.** Below 4,096 symbols the full
table wins by up to a tenth however few of them occur: it is under 32 KB, a
first-level cache. Above, the compact one wins unless nearly all occur. Streams
of 200,000 and a million values, cloud only, lose `4-7%` to it between 2^12 and
2^16 symbols when few occur, as they do from one in eight, and gain
`22-24%` above.

**512 does not matter.** From 64 to the whole alphabet, decoding took the same
time within `1%` for streams of up to 4,096 symbols that occur. Only its upper
end has a reason: a stream must not make the decoder ask for much more than it
carries.

**Counters stay `u64`.** `u32` ones took `0.92-0.94` of the time on one cloud
cell, 722 faces at 14 bits encoded at speed 10, and were flat elsewhere. The
laptop showed no gain, and cannot resolve such grids: they looked 22% slower on
a 9,800-face encode, taking them out did not bring the time back, and the old
binary copied to another folder was just as slow, `291` us against `223`. Copies
of one file differed by up to 12% there and a build's position by more, so a
difference under about 20% between two builds on grids of this size is not
evidence there.

Whole meshes, the rules kept against a binary search for the steps and decoder
tables from one in eight, in one binary with a copy of the latter as control,
180 cells of 32 to 23,762 faces with normals and texture coordinates, time over
theirs:

| Encode, speed 10 | Cloud | Windows | WSL |
| --- | ---: | ---: | ---: |
| 1,744 faces (`car`), 16 bits | `0.82` | `0.81` | `0.79` |
| 12,082 faces (`lamp`), 18 bits | `0.85` | `0.82` | `0.78` |
| 1,922 faces, 18 bits | `0.87` | `0.75` | `0.83` |
| 722 faces, 16 bits | `0.85` | `0.86` | `0.86` |
| 242 to 12,082 faces, 14-18 bits, mean of 27 | `0.96` | `0.96` | `0.96` |
| the same, 8 and 11 bits, mean of 18 | `1.02` | `1.01` | `1.01` |

The last row is the price of the extra load, where the full table was small
anyway. Over all 180 cells encode is `1.00` and decode `0.99-1.01`: the gain in
the decoder's tables is too small a part of a decode to see. The control strayed
by up to `13%` in single cells, so single cells that moved less say nothing.

The bytes are unchanged: 2,089 of 2,100 random cases matched C++, which ran out
of the 4 GB it was allowed in the other 11, and so did all 300 cells of
`small_mesh_matrix`.

Verdict: **landed**.

## What The C++ Compiler Does To Speed 10

2026-12-27. The laptop and a cloud Xeon disagreed at speed 10:
synthetic encode `3.10x` against `1.64x`, decode `2.02x`
against `3.15x`, large sequential encode `4.52-4.90x` against `1.82-2.61x`. The
port's own times are close on all of them. What moves is C++.

Microseconds per 1,000 faces, seeded sweep at speed 10:

| C++ build | C++ encode | C++ decode | encode | decode |
| --- | ---: | ---: | ---: | ---: |
| laptop, MSVC 19.44 | `54.6` | `20.1` | `3.10x` | `2.02x` |
| laptop, gcc 15.2 in WSL | `30.6` | `21.6` | `1.67x` | `1.95x` |
| cloud, gcc 13.3 | `37.7` | `35.6` | `1.69x` | `3.07x` |
| cloud, clang 18 | `52.9` | `21.1` | `2.35x` | `1.74x` |

**Encode.** C++ Draco appends each face index through `EncoderBuffer::Encode`,
which is a `std::vector::insert` of a few bytes. gcc inlines the insert into the
loop; MSVC and clang call it, and it calls `memmove`. The index loop alone, on
a 257 x 257 grid: `61` with MSVC, `40` with clang, `8.5` with gcc.

**Decode.** gcc 13 compiles the 12-byte copy in
`AttributeQuantizationTransform::InverseTransformAttribute` to `rep movsq`,
whose start-up dwarfs the copy. The function takes `18.4` of `40.0` on a
100 x 100 grid, and `0.8` with clang. Rebuilding that one file with
`-mstringop-strategy=libcall` took the whole decode from `47.7-56.6` to
`27.0-36.1` in three alternating runs. That copy accounts for most of the
gap between the cloud's `3x` and the other builds.

**Large sequential encode.** The compiler explains the laptop's step from
`4.52-4.90x` to `3.21-3.53x`. In the cloud part of the rest is page faults on
fresh output buffers, which weigh more on the faster side: told to keep freed
memory, glibc gives `2.22x` instead of `1.67x` at 600 x 600 and `2.11x` instead
of `1.71x` at 1200 x 1200, and no real change at 257 x 257, one run of each. The remainder was
not traced. With gcc the result also depends on link order: `libdraco.a` holds
several weak copies of `EncodeVarint<uint32_t>`, and linking the one with the
insert inlined halved the C++ encode in WSL, `72.8` to `34.9`.

The MSVC build is Draco's ordinary CMake Release, without debug iterators, so
the published figures are right for Windows and say so now.

Verdict: **diagnostic**.

## Decode On Linux ARM

2026-12-27. The first runs on GitHub's ARM machines read
decode at speeds 5 to 7 at `0.84-0.99x` of C++ built with gcc 13 and
`0.89-1.00x` with clang 18, on Neoverse-N2, and `0.85-1.02x` with gcc on
Neoverse-V3. On x64 the same speeds were level or ahead.

**Method.** All arms in one job on one machine, the builds rotated over five
rounds, C++ in the same process. Seven meshes: the first grid, fan, ribbon and
torus of the seeded sweep, a nearly flat grid, one with random heights, and one
whose heights take only the two ends of the range. Figures are geometric means
of C++ time over Rust time. A copy of one build stayed within 0.2% of it on ARM
and 1% on x64.

`perf` on the grid put the difference in two places: the parallelogram
predictor, 150 us against 115, and the connectivity decode, 200 us against 130.

| Change | Speed 5, N2, gcc | Speed 8, N2, gcc |
| --- | ---: | ---: |
| before | `0.889` | `0.952` |
| three components in registers, clamp and wrap out of line | `0.957` | `0.948` |
| the new face's own corners not checked | `0.978` | `0.972` |
| index comparisons without a saturated bound | `0.992` | `0.988` |

Before and after the first two changes, C++ with gcc unless noted:

| Processor | Speed 0 | 2 | 4 | 5 | 8 | 10 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Neoverse-N2 | `1.02 -> 1.05` | `1.03 -> 1.13` | `0.99 -> 1.09` | `0.89 -> 0.98` | `0.95 -> 0.97` | `1.54 -> 1.54` |
| Neoverse-N2, clang | `1.09 -> 1.11` | `1.11 -> 1.22` | `1.06 -> 1.16` | `0.95 -> 1.05` | `1.02 -> 1.04` | `1.74 -> 1.74` |
| Xeon 8573C | `1.26 -> 1.30` | `1.33 -> 1.45` | `1.32 -> 1.44` | `1.34 -> 1.43` | `1.45 -> 1.49` | `3.10 -> 3.05` |
| Xeon 6975P-C, clang | `1.14 -> 1.19` | `1.24 -> 1.38` | `1.23 -> 1.37` | `1.04 -> 1.11` | `1.07 -> 1.11` | `1.96 -> 1.95` |

Speed 10 runs none of the changed code; its spread is what moves there.

**The predictor.** A prediction usually reads the entry restored just before
it, so the values form one dependent chain. With the component count known only
at run time, each prediction went through a buffer, and the clamp and the wrap
stood on the chain as selects. Three components now stay in registers, and the
clamp and the wrap are a predicted branch away. The branch is not free where it
is taken often: on random heights at speed 5 the predictor with the buffer gone
and the selects kept was 1% faster than with the branch.

**The connectivity.** C, L and R tested both sides of each pair of corners for
range and for being free, and C did it twice. The new face's corners were
filled a few lines earlier. The instructions saved show on every processor
tried: `1.13 -> 1.18` at speed 5 on an EPYC 9V74.

**What did not hold.** A plain loop for the rANS refill instead of the
branchless one: `0.889 -> 0.897` at speed 5, faster on random heights and
slower on the torus and the grid, so it stays branchless. The index check was
suspected of not vectorising on aarch64; it does, but with the mask above.

What is left against C++ built with gcc on N2: random heights `0.91x` at speed 5
and `0.95x` at speed 8, the fan `0.92x` and `0.95x`, the other grids and the
torus at speed 8 `0.96-1.00x`. gcc's build of C++ is itself up to 10% faster
there than clang's; part of that is inlining the per-vertex observer of the
traversal.

Verdict: **landed**.

## Starting Workers During Wasm Loading

Verdict: `landed`. The old `preload` waited for wasm compilation before
creating workers. A busy calling thread delayed the continuation and the
workers could only start once the thread became free. Starting workers
immediately lets them load scripts while the calling thread is busy.

On Windows in headless Chromium 149.0.7827.55, each sample opened a fresh
page with uncached assets on loopback. Both revisions called `preload(4)`
on the same built decoder mesh entry. Only the pool implementation varied.
The page then occupied its main thread for a fixed interval. The timer
started after that interval and stopped when four concurrent decodes of
`quad_test_cpp.drc` (75 bytes each) had returned. The bytes were in memory
before preload. This measures startup latency with little decoding work.
It does not measure a particular renderer or shader compilation.

Each row covers 30 rounds after one warm-up per arm. The order of the
baseline, candidate and a second copy of the baseline rotated each round.
Times are medians in milliseconds with the observed range in parentheses.
Paired differences subtract the baseline in the same round.

| Busy time | Baseline | Early start | Paired difference | Control difference | Faster pairs |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 41.2 (34.3 to 46.6) | 34.9 (30.3 to 39.6) | -5.5 (-11.6 to 0.9) | +0.6 (-7.7 to 6.3) | 29/30 |
| 500 | 37.0 (32.3 to 41.8) | 32.8 (27.3 to 37.9) | -4.3 (-10.6 to 1.4) | +0.3 (-5.6 to 7.5) | 27/30 |

After building the npm decoder, run from the repository root.

```sh
node web/scripts/bench-worker-preload.mjs a30b407a 981a2532 30 100
node web/scripts/bench-worker-preload.mjs a30b407a 981a2532 30 500
```

## Sequential Quantization Into Predictor Values

The sequential point-cloud encoder wrote the quantized integers of a `Float32`
attribute into a byte-packed portable attribute, then read them into the
predictor's integer buffer. `6dbe07f0` writes them into that buffer directly in
the selected point order. Meshes keep the portable attribute because their
predictors can inspect it.

This compares the `draco-core` 2.8.0 source with the 2.8.1 source, which
differs in this change alone. Windows x64, Ryzen AI 7 350, rustc 1.101.0, one
encoder thread, release build with one codegen unit and no LTO. Both versions
and a second copy of 2.8.0 as the control were linked into one process, pinned
to one fast core at high priority. Each cell ran 12 rounds over all six arm
orders, each sample timing at least about 60 ms of encodes after a warm-up.
The sweep ran twice on different cores.

The clouds are two 3D Gaussian splat scenes, sampled by stride where the count
is below the scene's own. The first attribute is the position at 14 bits. The
others are one-component GENERIC attributes at 10 bits. The Int32 rows are not
quantized, so the change does not reach them.

Times are medians of the first sweep in milliseconds. Differences are medians
of the per-round change in percent against 2.8.0, first sweep / second sweep.

| Cloud | Points | Attributes | Speed | 2.8.0 | 2.8.1 | 2.8.1 change | Control change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Train | 20,000 | 1 | 5 | 0.59 | 0.53 | -11.4 / -6.6 | -2.8 / -1.7 |
| Train | 20,000 | 2 | 5 | 0.76 | 0.68 | -9.4 / -7.8 | -0.2 / -0.9 |
| Train | 20,000 | 4 | 5 | 1.20 | 1.05 | -11.8 / -16.3 | -2.2 / -0.9 |
| Train | 20,000 | 8 | 5 | 1.99 | 1.73 | -12.8 / -11.2 | -1.4 / -1.7 |
| Train | 20,000 | 16 | 5 | 3.49 | 3.03 | -12.9 / -12.4 | -0.4 / +0.1 |
| Train | 20,000 | 32 | 5 | 6.79 | 5.92 | -12.8 / -13.4 | -0.7 / -0.9 |
| Train | 20,000 | 56 | 5 | 11.63 | 10.12 | -12.1 / -12.6 | -0.4 / +0.4 |
| Train | 200,000 | 1 | 5 | 5.69 | 4.95 | -12.8 / -12.9 | -0.3 / -0.5 |
| Train | 200,000 | 2 | 5 | 7.58 | 6.54 | -13.6 / -13.9 | +0.9 / +0.7 |
| Train | 200,000 | 4 | 5 | 12.26 | 10.35 | -15.6 / -14.6 | -0.8 / -0.1 |
| Train | 200,000 | 8 | 5 | 20.11 | 17.23 | -14.0 / -13.9 | -0.2 / +0.4 |
| Train | 200,000 | 16 | 5 | 35.23 | 29.30 | -17.0 / -13.5 | +1.1 / -0.2 |
| Train | 200,000 | 32 | 5 | 66.45 | 56.96 | -15.1 / -15.1 | -0.3 / +0.7 |
| Train | 200,000 | 56 | 5 | 105.67 | 90.50 | -14.7 / -16.3 | +0.4 / +0.5 |
| Train | 1,074,761 | 1 | 5 | 31.79 | 27.98 | -11.7 / -11.6 | +0.1 / -0.1 |
| Train | 200,000 | 1 | 0 | 5.71 | 5.02 | -12.6 / -13.1 | -0.4 / +0.5 |
| Train | 200,000 | 1 | 10 | 5.73 | 4.98 | -13.5 / -13.1 | -0.2 / +1.0 |
| Train | 1,074,761 | 8 | 5 | 111.89 | 93.19 | -16.6 / -14.9 | -0.7 / +1.5 |
| Train | 200,000 | 8 | 0 | 19.68 | 17.22 | -12.8 / -14.5 | +1.1 / +0.5 |
| Train | 200,000 | 8 | 10 | 20.42 | 17.64 | -13.7 / -20.8 | +0.3 / -1.3 |
| Train | 1,074,761 | 56 | 5 | 619.18 | 508.87 | -17.9 / -17.5 | -0.4 / -0.4 |
| Train | 200,000 | 56 | 0 | 107.49 | 91.98 | -15.3 / -16.0 | -0.9 / -0.4 |
| Train | 200,000 | 56 | 10 | 114.89 | 98.02 | -14.2 / -15.2 | +1.1 / +0.6 |
| Train (Int32) | 20,000 | 56 | 5 | 9.35 | 9.43 | +1.1 / +0.2 | +2.8 / +1.2 |
| Train (Int32) | 200,000 | 8 | 5 | 16.38 | 16.50 | +0.6 / +2.7 | +0.7 / +2.3 |
| Playroom | 200,000 | 1 | 5 | 5.73 | 5.09 | -11.5 / -11.9 | +1.8 / +1.1 |
| Playroom | 200,000 | 8 | 5 | 20.13 | 17.96 | -10.5 / -13.3 | -0.3 / +0.1 |
| Playroom | 200,000 | 56 | 5 | 116.34 | 101.09 | -13.5 / -14.9 | -0.5 / +0.2 |

2.8.1 was faster in every round of every quantized cell in both sweeps.
Averaged over the two sweeps the cells lie between -8.6% and -17.7%. The
attribute count hardly matters. The gain is smallest at 20,000 points with one
or two attributes. The Int32 cells moved with the control. All arms wrote the
same bytes in every cell.

The data is splat scenes on one machine, so scans and other processors are not
covered. The harness is `.scratch/bench-core-281` on the branch
`probe/core-281-sequential-encode`.

Verdict: **landed**.
