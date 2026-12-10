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
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(size: usize) {
    let now = CURRENT.fetch_add(size, Ordering::Relaxed) + size;
    PEAK.fetch_max(now, Ordering::Relaxed);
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
            grew(layout.size());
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
            grew(new_size);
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

#[test]
fn transforms_do_not_copy_buffers_they_leave_alone() {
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
