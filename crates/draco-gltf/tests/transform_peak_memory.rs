//! The in-place transforms of an import change a document and a buffer or
//! two, and so keep only those to roll back to: a large buffer they do not
//! touch is never copied. A counting allocator measures the peak during each
//! call; the whole file is one test so nothing else allocates meanwhile.
#![cfg(feature = "write")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use draco_gltf::{
    parse_with_options, DracoDecodeOptions, ExtensionRegistry, ResourceLimits, ResourceResolver,
    ValidationProfile,
};

struct Counting;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static LIVE_PEAK: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

static CALLS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);

fn grew(size: usize, previous: usize) {
    CALLS.fetch_add(1, Ordering::Relaxed);
    REQUESTED.fetch_add(size, Ordering::Relaxed);
    let now = CURRENT.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(now, Ordering::Relaxed);
    // At the allocator boundary a successful reallocation replaces its old
    // layout. The live total excludes that old block, even on a move.
    LIVE_PEAK.fetch_max(now - previous, Ordering::Relaxed);
}

// SAFETY: every method forwards to `System` with the caller's arguments
// unchanged, so `System`'s guarantees are the allocator's; the counters are
// bookkeeping beside it.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract, which
        // is `System::alloc`'s.
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            grew(layout.size(), 0);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: `pointer` came from `alloc` or `realloc` above, both of
        // which return `System`'s pointers, with this `layout`.
        unsafe { System.dealloc(pointer, layout) };
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: as for `dealloc`, `pointer` is `System`'s and `layout` its
        // own; the caller upholds the rest of the contract.
        let moved = unsafe { System.realloc(pointer, layout, new_size) };
        if !moved.is_null() {
            // Counted as a fresh block beside the old one, the most a move
            // can hold at once.
            grew(new_size, layout.size());
            CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
        }
        moved
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Bytes allocated at the peak of `run`, past what was live before it.
fn peak_during<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = CURRENT.load(Ordering::Relaxed);
    LIVE_PEAK.store(before, Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let value = run();
    (value, PEAK.load(Ordering::Relaxed) - before)
}

const LARGE: usize = 8 << 20;

struct Resources;

impl ResourceResolver for Resources {
    fn resolve(&self, uri: &str) -> Result<Vec<u8>, draco_gltf::GltfError> {
        Ok(match uri {
            "large.bin" => vec![7; LARGE],
            "stream.bin" => meshopt_vertex_stream(),
            other => panic!("unexpected resource {other}"),
        })
    }
}

/// One vertex of four zero deltas: the decoded value is the tail baseline
/// `[1, 2, 3, 4]`.
fn meshopt_vertex_stream() -> Vec<u8> {
    let mut stream = vec![0xa0u8];
    for _ in 0..4 {
        stream.push(0x03);
        stream.resize(stream.len() + 16, 0);
    }
    stream.resize(stream.len() + 28, 0);
    stream.extend_from_slice(&[1, 2, 3, 4]);
    stream
}

fn import(json: &str) -> draco_gltf::Import {
    parse_with_options(
        json.as_bytes(),
        None,
        Some(&Resources),
        &ResourceLimits::default(),
        &DracoDecodeOptions::default(),
        ValidationProfile::Gltf20,
        &ExtensionRegistry::default(),
    )
    .unwrap()
}

#[cfg(all(feature = "draco-encode", feature = "test"))]
#[path = "support/batch_peak.rs"]
mod batch_peak;

#[test]
fn transforms_do_not_copy_buffers_they_leave_alone() {
    #[cfg(all(feature = "draco-encode", feature = "test"))]
    if std::env::var_os("DRACO_GLTF_BATCH_PEAK").is_some() {
        batch_peak::run();
    }
    #[cfg(feature = "draco-encode")]
    batch_allocations();
    // The image goes into the small first buffer; the large one stays put.
    let mut embedding = import(&format!(
        r#"{{"asset":{{"version":"2.0"}},
        "buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AQIDBA=="}},
                   {{"byteLength":{LARGE},"uri":"large.bin"}}],
        "bufferViews":[{{"buffer":1,"byteLength":{LARGE}}}],
        "images":[{{"uri":"data:image/png;base64,iVBORw0KGgo="}}]}}"#
    ));
    let (embedded, peak) = peak_during(|| {
        embedding
            .embed_images_in_place(None, &ResourceLimits::default())
            .unwrap()
    });
    assert_eq!(embedded, 1);
    assert!(peak < LARGE / 4, "embedding peaked at {peak} bytes");

    let stream = meshopt_vertex_stream().len();
    let mut materializing = import(&format!(
        r#"{{"asset":{{"version":"2.0"}},
        "extensionsUsed":["EXT_meshopt_compression"],
        "extensionsRequired":["EXT_meshopt_compression"],
        "buffers":[{{"byteLength":{stream},"uri":"stream.bin"}},
                   {{"byteLength":4,"extensions":{{"EXT_meshopt_compression":{{"fallback":true}}}}}},
                   {{"byteLength":{LARGE},"uri":"large.bin"}}],
        "bufferViews":[{{"buffer":1,"byteLength":4,
            "extensions":{{"EXT_meshopt_compression":{{"buffer":0,"byteLength":{stream},
                "byteStride":4,"count":1,"mode":"ATTRIBUTES"}}}}}},
            {{"buffer":2,"byteLength":{LARGE}}}]}}"#
    ));
    let (materialized, peak) =
        peak_during(|| materializing.materialize_meshopt_in_place().unwrap());
    assert!(materialized);
    assert!(peak < LARGE / 4, "materializing peaked at {peak} bytes");
    assert_eq!(materializing.resources.buffers.len(), 2);
}

// Keep both paths in this process and on the same allocator. This measures
// requests, including reallocations at their new size, not elapsed time.
#[cfg(feature = "draco-encode")]
fn batch_allocations() {
    use draco_gltf::{CompressionMode, CompressionOptions, MeshIndex, PrimitiveIndex};
    for count in [8, 32] {
        let primitives = vec![r#"{"attributes":{"POSITION":0}}"#; count].join(",");
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},
            "buffers":[{{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"type":"VEC3","count":3,"min":[0,0,0],"max":[1,1,0]}}],
            "meshes":[{{"primitives":[{primitives}]}}]}}"#
        );
        let selected: Vec<_> = (0..count)
            .map(|n| PrimitiveIndex::new(MeshIndex(0), n))
            .collect();
        for mode in [CompressionMode::DracoOnly, CompressionMode::Fallback] {
            let mut options = CompressionOptions::default();
            options.mode = mode;
            let measure = |batch: bool| {
                let mut scene = import(&json);
                CALLS.store(0, Ordering::Relaxed);
                REQUESTED.store(0, Ordering::Relaxed);
                let (_, peak) = peak_during(|| {
                    if batch {
                        scene.compress_primitives(&selected, options).unwrap();
                    } else {
                        for p in &selected {
                            scene
                                .compress_primitive(p.mesh, p.primitive, options)
                                .unwrap();
                        }
                    }
                });
                let calls = CALLS.load(Ordering::Relaxed);
                let requested = REQUESTED.load(Ordering::Relaxed);
                let bytes: usize = scene.resources.buffers.iter().map(Vec::len).sum();
                eprintln!("{mode:?} n={count} batch={batch} calls={calls} requested={requested} peak={peak} output={bytes}");
                (calls, requested, bytes)
            };
            let single = measure(false);
            let batch = measure(true);
            assert_eq!(single.2, batch.2);
            assert!(batch.0 < single.0 && batch.1 < single.1);
        }
    }
}
