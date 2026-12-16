//! EdgeBreaker connectivity decoder.
//!
//! [`MeshEdgebreakerDecoder`] reconstructs mesh topology from the EdgeBreaker
//! symbol stream (C, L, R, S, E), rebuilding the corner table and the
//! data-to-corner maps the attribute decoders need. Per-symbol traversal is
//! delegated to a pluggable traversal decoder. Port of Draco's
//! `mesh_edgebreaker_decoder.h`.

use crate::corner_table::CornerTable;
use crate::decoder_buffer::DecoderBuffer;
use crate::edgebreaker_connectivity_decoder::{
    EdgebreakerConnectivityDecoder, EdgebreakerTraversalDecoder,
};
use crate::geometry_indices::{CornerIndex, VertexIndex};
use crate::mesh::Mesh;
use crate::mesh_edgebreaker_shared::{EdgeFaceName, EdgebreakerSymbol, TopologySplitEventData};
use crate::rans_bit_decoder::RAnsBitDecoder;
use crate::status::{error_status, DracoError, Status};

/// Symbol id for each low-three-bit traversal pattern: C is `0`, a lone clear
/// bit, and S, L, R and E are `1`, `3`, `5` and `7`. The even nonzero entries
/// cannot be indexed, because a three-bit pattern always has its low bit set.
const TOPOLOGY_PATTERN_TO_SYMBOL: [u32; 8] = [
    EdgebreakerSymbol::Center as u32,
    EdgebreakerSymbol::Split as u32,
    EdgebreakerSymbol::Center as u32,
    EdgebreakerSymbol::Left as u32,
    EdgebreakerSymbol::Center as u32,
    EdgebreakerSymbol::Right as u32,
    EdgebreakerSymbol::Center as u32,
    EdgebreakerSymbol::End as u32,
];

pub struct MeshEdgebreakerDecoder {
    data_to_corner_map: Option<Vec<u32>>,
    attribute_seam_corners: Vec<Vec<u32>>,
    // Traversal order for attribute decoding (matches C++ processed_connectivity_corners_)
    processed_connectivity_corners: Vec<u32>,
    // Corner table built during connectivity decoding, with proper opposite mappings
    corner_table: Option<crate::corner_table::CornerTable>,
    traversal_decoder_type: u8,
    vertex_to_corner_map: Vec<u32>,
    is_vert_hole: Vec<bool>,
}

impl Default for MeshEdgebreakerDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshEdgebreakerDecoder {
    pub fn new() -> Self {
        Self {
            data_to_corner_map: None,
            attribute_seam_corners: Vec::new(),
            processed_connectivity_corners: Vec::new(),
            corner_table: None,
            traversal_decoder_type: 0,
            vertex_to_corner_map: Vec::new(),
            is_vert_hole: Vec::new(),
        }
    }

    pub fn get_corner_table(&self) -> Option<&crate::corner_table::CornerTable> {
        self.corner_table.as_ref()
    }

    pub fn take_corner_table(&mut self) -> Option<crate::corner_table::CornerTable> {
        self.corner_table.take()
    }

    pub fn take_data_to_corner_map(&mut self) -> Option<Vec<u32>> {
        self.data_to_corner_map.take()
    }

    pub fn take_attribute_seam_corners(&mut self) -> Vec<Vec<u32>> {
        std::mem::take(&mut self.attribute_seam_corners)
    }

    pub fn get_attribute_seam_corners(&self, attribute_index: usize) -> Option<&Vec<u32>> {
        self.attribute_seam_corners.get(attribute_index)
    }

    pub fn take_processed_connectivity_corners(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.processed_connectivity_corners)
    }

    pub fn take_vertex_to_corner_map(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.vertex_to_corner_map)
    }

    pub fn take_is_vert_hole(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.is_vert_hole)
    }

    pub fn get_traversal_decoder_type(&self) -> u8 {
        self.traversal_decoder_type
    }

    pub fn decode_connectivity(
        &mut self,
        in_buffer: &mut DecoderBuffer,
        out_mesh: &mut Mesh,
    ) -> Status {
        self.data_to_corner_map = None;

        let version_major = in_buffer.version_major();
        let version_minor = in_buffer.version_minor();
        let bitstream_version = crate::version::bitstream_version(version_major, version_minor);
        if bitstream_version < 0x0202 && !cfg!(feature = "legacy_bitstream_decode") {
            return Err(DracoError::bitstream_version_unsupported());
        }

        // Traversal decoder type is always present (C++ reads unconditionally in InitializeDecoder).
        self.traversal_decoder_type = in_buffer.decode_u8().map_err(|_| {
            DracoError::general("Failed to read traversal decoder type".to_string())
        })?;
        // Type 0 = Standard, Type 1 = Predictive (deprecated), Type 2 = Valence.
        if self.traversal_decoder_type > 2 {
            return Err(DracoError::general(format!(
                "Unsupported Edgebreaker traversal decoder type: {}",
                self.traversal_decoder_type
            )));
        }
        if self.traversal_decoder_type == 1 && !cfg!(feature = "legacy_bitstream_decode") {
            return Err(DracoError::unsupported_feature(
                "Edgebreaker predictive traversal decode is not supported".to_string(),
            ));
        }
        if self.traversal_decoder_type == 2 && !cfg!(feature = "edgebreaker_valence_decode") {
            return Err(DracoError::general(
                "Edgebreaker valence traversal decode support is disabled".to_string(),
            ));
        }

        let mut _num_new_vertices = 0;
        if bitstream_version < 0x0202 {
            if bitstream_version < 0x0200 {
                _num_new_vertices = in_buffer.decode_u32().map_err(|_| {
                    DracoError::general("Failed to read num_new_vertices".to_string())
                })?;
            } else {
                _num_new_vertices = in_buffer
                    .decode_varint_u32()
                    .map_err(|err| err.context("Failed to read num_new_vertices"))?;
            }
        }

        let num_encoded_vertices = if bitstream_version < 0x0200 {
            in_buffer.decode_u32().map_err(|_| {
                DracoError::general("Failed to read num_encoded_vertices".to_string())
            })?
        } else {
            in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read num_encoded_vertices"))?
        };

        let num_faces = if bitstream_version < 0x0200 {
            in_buffer
                .decode_u32()
                .map_err(|_| DracoError::general("Failed to read num_faces".to_string()))?
        } else {
            in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read num_faces"))?
        };

        let num_attribute_data = in_buffer
            .decode_u8()
            .map_err(|_| DracoError::general("Failed to read attribute data count".to_string()))?;

        // Reject impossible geometry counts before allocating face and
        // connectivity storage. These mirror the C++ MeshEdgebreakerDecoderImpl
        // checks and are pure geometric invariants, so they remain valid for
        // heavily compressed (valence/rANS) streams where the input byte size is
        // not a usable bound. Cheap, run once per decode, off the hot path.
        if num_faces > u32::MAX / 3 {
            return Err(DracoError::general(
                "Edgebreaker num_faces exceeds maximum".to_string(),
            ));
        }
        if num_encoded_vertices as u64 > num_faces as u64 * 3 {
            return Err(DracoError::general(
                "Edgebreaker num_encoded_vertices exceeds 3 * num_faces".to_string(),
            ));
        }
        // A manifold mesh with |num_faces| faces needs at least 3*num_faces/2
        // edges, while |num_encoded_vertices| vertices can form at most
        // V*(V-1)/2 edges. If the latter is smaller the counts are impossible.
        let min_num_face_edges = 3u64 * num_faces as u64 / 2;
        let num_encoded_vertices_64 = num_encoded_vertices as u64;
        let max_num_vertex_edges =
            num_encoded_vertices_64 * num_encoded_vertices_64.saturating_sub(1) / 2;
        if max_num_vertex_edges < min_num_face_edges {
            return Err(DracoError::general(
                "Edgebreaker vertex/face counts cannot form a manifold mesh".to_string(),
            ));
        }

        let num_symbols = if bitstream_version < 0x0200 {
            in_buffer
                .decode_u32()
                .map_err(|_| DracoError::general("Failed to read symbol count".to_string()))?
                as usize
        } else {
            in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read symbol count"))? as usize
        };

        let num_split_symbols = if bitstream_version < 0x0200 {
            in_buffer
                .decode_u32()
                .map_err(|_| DracoError::general("Failed to read split symbol count".to_string()))?
                as usize
        } else {
            in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read split symbol count"))?
                as usize
        };

        // Symbol-count invariants (mirrors C++): the initial face of each
        // connected component may be unencoded, so |num_faces| is between
        // |num_symbols| and num_symbols * 4/3, and split symbols are a subset of
        // all symbols. These bound the connectivity allocations below without
        // relying on input size.
        if (num_faces as usize) < num_symbols {
            return Err(DracoError::general(
                "Edgebreaker num_faces is smaller than num_symbols".to_string(),
            ));
        }
        let max_encoded_faces = num_symbols + num_symbols / 3;
        if num_faces as usize > max_encoded_faces {
            return Err(DracoError::general(
                "Edgebreaker num_faces exceeds maximum implied by num_symbols".to_string(),
            ));
        }
        if num_split_symbols > num_symbols {
            return Err(DracoError::general(
                "Edgebreaker num_split_symbols exceeds num_symbols".to_string(),
            ));
        }

        // Last, once the counts have been found coherent: a malformed file has
        // to report as malformed, and only a file that got this far can be
        // refused honestly for being large rather than wrong. Every encoded
        // vertex produces at least one decoded point (attribute seams can only
        // increase the count), so `num_encoded_vertices` is a lower bound on
        // the decoded point count.
        in_buffer.check_faces(num_faces as usize)?;
        in_buffer.check_points(num_encoded_vertices as usize)?;

        // Deliberately not sized from |num_faces| here. The faces are written
        // further down from the corner table the traversal actually built, so
        // reserving for the declared count buys nothing and lets a few hundred
        // bytes of malformed input ask for gigabytes -- ahead of the checks
        // below that would have rejected the stream anyway.
        out_mesh.set_num_points(num_encoded_vertices as usize);

        // Read hole/topology split events.
        // Draco stores these events inline for v2.2+, but for older streams (<2.2)
        // they are stored after the traversal buffer, and the traversal buffer size
        // is explicitly encoded.
        let (topology_split_data, topology_split_decoded_bytes) = if bitstream_version < 0x0202 {
            let encoded_connectivity_size = if bitstream_version < 0x0200 {
                in_buffer.decode_u32().map_err(|_| {
                    DracoError::general("Failed to read encoded_connectivity_size".to_string())
                })? as usize
            } else {
                in_buffer
                    .decode_varint_u32()
                    .map_err(|err| err.context("Failed to read encoded_connectivity_size"))?
                    as usize
            };

            if encoded_connectivity_size == 0
                || encoded_connectivity_size > in_buffer.remaining_size()
            {
                return Err(DracoError::general(
                    "Invalid encoded_connectivity_size".to_string(),
                ));
            }

            // Decode events from a temporary buffer starting at the end of the
            // traversal buffer, while keeping |in_buffer| positioned at the start
            // of the traversal buffer.
            let remaining = in_buffer.remaining_data();
            let events_slice = &remaining[encoded_connectivity_size..];
            let mut event_buffer = DecoderBuffer::new(events_slice);
            event_buffer.set_version(version_major, version_minor);

            let (events, decoded_bytes) = Self::decode_hole_and_topology_split_events(
                &mut event_buffer,
                bitstream_version,
                num_faces as usize,
            )?;
            (events, decoded_bytes)
        } else {
            let events = Self::decode_topology_split_events_inline(
                in_buffer,
                bitstream_version,
                num_faces as usize,
            )?;
            (events, 0)
        };

        // Validate split data count.
        if topology_split_data.len() > num_split_symbols {
            return Err(error_status(format!(
                "Split event count exceeds split-symbol count (split_symbols={num_split_symbols}, events={})",
                topology_split_data.len()
            )));
        }

        // Read symbol stream
        // The encoder generates symbols Top-Down (Root->Leaf).
        // The decoder must process them Bottom-Up (Leaf->Root).
        // So we must reverse the stream.
        // NOTE: The valence (type 2) and predictive (type 1) traversals read the
        // main symbol stream on demand as region 1 below, so skip the eager
        // standard-path decode here.
        let symbols = if self.traversal_decoder_type == 1 || self.traversal_decoder_type == 2 {
            Vec::new()
        } else {
            Self::decode_symbol_stream(in_buffer, num_symbols)?
        };

        // Reconstruct topology.
        // Draco allows up to (num_encoded_vertices + num_split_symbols) vertices during
        // connectivity decoding because split symbols can introduce temporary vertices
        // that are eliminated during deduplication.
        let max_num_vertices = (num_encoded_vertices as usize).saturating_add(num_split_symbols);

        self.reconstruct_mesh(
            &symbols,
            &topology_split_data,
            out_mesh,
            num_faces as usize,
            max_num_vertices,
            num_attribute_data,
            num_symbols,
            in_buffer,
        )?;

        // For pre-v2.2 streams, the hole/topology split event payload was decoded
        // from a temporary buffer, and the main buffer is now positioned at the
        // start of that payload. Advance it so attribute decoding starts at the
        // correct location.
        if topology_split_decoded_bytes > 0 {
            if topology_split_decoded_bytes > in_buffer.remaining_size() {
                return Err(DracoError::general(
                    "Invalid topology split decoded byte count".to_string(),
                ));
            }
            in_buffer.try_advance(topology_split_decoded_bytes)?;
        }

        Ok(())
    }

    fn decode_hole_and_topology_split_events(
        in_buffer: &mut DecoderBuffer,
        bitstream_version: u16,
        num_faces: usize,
    ) -> Result<(Vec<TopologySplitEventData>, usize), DracoError> {
        // Matches MeshEdgebreakerDecoderImpl::DecodeHoleAndTopologySplitEvents.
        let num_topology_splits = if bitstream_version < 0x0200 {
            in_buffer.decode_u32().map_err(|_| {
                DracoError::general("Failed to read num_topology_splits".to_string())
            })?
        } else {
            in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read num_topology_splits"))?
        };

        if num_topology_splits as usize > num_faces {
            return Err(DracoError::general(
                "Topology split count exceeds face count".to_string(),
            ));
        }

        // Every topology split event consumes payload bytes - a varint pair, or
        // a fixed u32/u32/u8 below 1.2 - so one byte per event is a floor, not
        // an average. That makes this guard sound where the one-bit-per-point
        // guards were not, and it is what stops a tiny malformed input driving a
        // large CPU-only scan through events that are not there. It stays.
        if num_topology_splits as usize > in_buffer.remaining_size() {
            return Err(DracoError::general(format!(
                "Topology split count {num_topology_splits} exceeds the {} bytes left to hold it",
                in_buffer.remaining_size()
            )));
        }

        // Cap the pre-reservation by the remaining byte budget as a second line
        // of defense against malformed counts.
        let mut events: Vec<TopologySplitEventData> =
            Vec::with_capacity((num_topology_splits as usize).min(in_buffer.remaining_size()));
        if num_topology_splits > 0 {
            if bitstream_version < 0x0102 {
                // Legacy (<1.2): absolute IDs + explicit edge byte.
                for _ in 0..num_topology_splits {
                    let split_symbol_id = in_buffer.decode_u32().map_err(|_| {
                        DracoError::general("Failed to read split_symbol_id".to_string())
                    })?;
                    let source_symbol_id = in_buffer.decode_u32().map_err(|_| {
                        DracoError::general("Failed to read source_symbol_id".to_string())
                    })?;
                    let edge_data = in_buffer.decode_u8().map_err(|_| {
                        DracoError::general("Failed to read source_edge byte".to_string())
                    })?;
                    events.push(TopologySplitEventData {
                        split_symbol_id,
                        source_symbol_id,
                        source_edge: if (edge_data & 1) == 0 {
                            crate::mesh_edgebreaker_shared::EdgeFaceName::LeftFaceEdge
                        } else {
                            crate::mesh_edgebreaker_shared::EdgeFaceName::RightFaceEdge
                        },
                    });
                }
            } else {
                // Delta + varint IDs.
                let mut last_source_symbol_id: i32 = 0;
                for _ in 0..num_topology_splits {
                    let delta = in_buffer
                        .decode_varint_u32()
                        .map_err(|err| err.context("Failed to read source symbol delta"))?
                        as i32;
                    // Wrapping matches C++ int arithmetic; malformed deltas must
                    // not panic under overflow checks.
                    let source_symbol_id = last_source_symbol_id.wrapping_add(delta);

                    let split_delta = in_buffer
                        .decode_varint_u32()
                        .map_err(|err| err.context("Failed to read split symbol delta"))?
                        as i32;
                    if split_delta > source_symbol_id {
                        return Err(DracoError::general(
                            "Invalid split symbol delta".to_string(),
                        ));
                    }
                    let split_symbol_id = source_symbol_id.wrapping_sub(split_delta);

                    events.push(TopologySplitEventData {
                        split_symbol_id: split_symbol_id as u32,
                        source_symbol_id: source_symbol_id as u32,
                        source_edge: crate::mesh_edgebreaker_shared::EdgeFaceName::LeftFaceEdge,
                    });

                    last_source_symbol_id = source_symbol_id;
                }

                // Split edges are bit-coded; for <2.2 streams the decoder reads 2 bits.
                if !events.is_empty() {
                    in_buffer.start_bit_decoding(false).map_err(|_| {
                        DracoError::general(
                            "Failed to start bit decoding for split-event source_edge bits"
                                .to_string(),
                        )
                    })?;
                    for event in &mut events {
                        let bits = if bitstream_version < 0x0202 { 2 } else { 1 };
                        let edge_data =
                            in_buffer
                                .decode_least_significant_bits32(bits)
                                .map_err(|_| {
                                    DracoError::general(
                                        "Failed to read split-event source_edge bits".to_string(),
                                    )
                                })?;
                        event.source_edge = if (edge_data & 1) == 0 {
                            crate::mesh_edgebreaker_shared::EdgeFaceName::LeftFaceEdge
                        } else {
                            crate::mesh_edgebreaker_shared::EdgeFaceName::RightFaceEdge
                        };
                    }
                    in_buffer.end_bit_decoding();
                }
            }
        }

        Self::skip_hole_events(in_buffer, bitstream_version)?;
        Ok((events, in_buffer.position()))
    }

    fn skip_hole_events(
        in_buffer: &mut DecoderBuffer,
        bitstream_version: u16,
    ) -> Result<(), DracoError> {
        // Hole events are present only for older streams (<2.1). The C++ decoder
        // parses them but never uses them (dead/legacy data), so we just need to
        // advance the buffer past the hole event data.
        let mut num_hole_events: u32 = 0;
        if bitstream_version < 0x0200 {
            num_hole_events = in_buffer
                .decode_u32()
                .map_err(|_| DracoError::general("Failed to read num_hole_events".to_string()))?;
        } else if bitstream_version < 0x0201 {
            num_hole_events = in_buffer
                .decode_varint_u32()
                .map_err(|err| err.context("Failed to read num_hole_events"))?;
        }

        if num_hole_events > 0 {
            if bitstream_version < 0x0102 {
                for _ in 0..num_hole_events {
                    // Legacy: raw i32 symbol id.
                    let _sym_id: i32 = in_buffer.decode::<i32>().map_err(|_| {
                        DracoError::general("Failed to read hole event".to_string())
                    })?;
                }
            } else {
                // Delta + varint. The deltas accumulate into symbol ids, but
                // nothing here reads them, so only the buffer position matters
                // -- and summing attacker-chosen deltas into an `i32` that no
                // one looks at is an overflow with no upside.
                for _ in 0..num_hole_events {
                    in_buffer
                        .decode_varint_u32()
                        .map_err(|err| err.context("Failed to read hole event delta"))?;
                }
            }
        }

        Ok(())
    }

    fn decode_topology_split_events_inline(
        in_buffer: &mut DecoderBuffer,
        bitstream_version: u16,
        num_faces: usize,
    ) -> Result<Vec<TopologySplitEventData>, DracoError> {
        // Inline event format is only used in v2.2+ streams.
        if bitstream_version < 0x0202 {
            return Ok(Vec::new());
        }

        let num_events = in_buffer
            .decode_varint_u32()
            .map_err(|err| err.context("Failed to read split event count"))?
            as usize;
        if num_events > num_faces {
            return Err(DracoError::general(
                "Topology split count exceeds face count".to_string(),
            ));
        }
        // Cap the pre-reservation by the remaining byte budget: each event
        // consumes at least one byte, so a larger count cannot be satisfied.
        let mut events = Vec::with_capacity(num_events.min(in_buffer.remaining_size()));

        if num_events > 0 {
            let mut last_source_symbol_id: i32 = 0;
            for _ in 0..num_events {
                let delta = in_buffer
                    .decode_varint_u32()
                    .map_err(|err| err.context("Failed to read source symbol delta"))?
                    as i32;
                // Wrapping matches C++ int arithmetic; malformed deltas must not
                // panic under overflow checks.
                let source_symbol_id = last_source_symbol_id.wrapping_add(delta);

                let split_delta = in_buffer
                    .decode_varint_u32()
                    .map_err(|err| err.context("Failed to read split symbol delta"))?
                    as i32;
                let split_symbol_id = source_symbol_id.wrapping_sub(split_delta);

                events.push(TopologySplitEventData {
                    split_symbol_id: split_symbol_id as u32,
                    source_symbol_id: source_symbol_id as u32,
                    source_edge: crate::mesh_edgebreaker_shared::EdgeFaceName::LeftFaceEdge,
                });

                last_source_symbol_id = source_symbol_id;
            }
        }

        if num_events > 0 {
            in_buffer.start_bit_decoding(false).map_err(|_| {
                DracoError::general(
                    "Failed to start bit decoding for split-event source_edge bits".to_string(),
                )
            })?;
            for event in &mut events {
                let edge_bit = in_buffer.decode_least_significant_bits32(1).map_err(|_| {
                    DracoError::general("Failed to read split-event source_edge bit".to_string())
                })?;
                event.source_edge = if edge_bit == 0 {
                    crate::mesh_edgebreaker_shared::EdgeFaceName::LeftFaceEdge
                } else {
                    crate::mesh_edgebreaker_shared::EdgeFaceName::RightFaceEdge
                };
            }
            in_buffer.end_bit_decoding();
        }

        Ok(events)
    }

    // NOTE: Legacy (<2.2) split/hole event decoding is handled by
    // decode_hole_and_topology_split_events().

    // Mesh reconstruction requires 8 parameters: symbols, topology split data, output mesh,
    // size constraints, attribute count, num_symbols for valence path, and decoder buffer. Each
    // parameter controls a different aspect of the complex topology reconstruction process.
    #[allow(clippy::too_many_arguments)]
    fn reconstruct_mesh<'a>(
        &mut self,
        symbols: &[u32],
        topology_split_data: &[TopologySplitEventData],
        mesh: &mut Mesh,
        total_num_faces: usize,
        max_num_vertices: usize,
        num_attribute_data: u8,
        num_symbols: usize,
        in_buffer: &mut DecoderBuffer<'a>,
    ) -> Result<usize, DracoError> {
        // Standard traversal pre-decodes |symbols|; valence/predictive read them on
        // demand, so fall back to the header symbol count.
        let actual_num_symbols =
            if self.traversal_decoder_type == 1 || self.traversal_decoder_type == 2 {
                num_symbols
            } else {
                symbols.len()
            };

        // How many faces to reserve corner storage for: the header's own count,
        // which the caller has already checked against the symbol count, capped
        // by what the remaining bytes could describe at four faces per byte.
        //
        // The header count is exact for a well-formed stream, so the table is
        // allocated once and neither grows nor over-reserves -- the `min`
        // means the ratio can never inflate a truthful file's reservation,
        // only bound a lying one's, so the ratio's only cost is the
        // hostile-input allocation budget it permits. The cap is what keeps a
        // claim of billions from being honoured: past it the reservation
        // falls short and the table grows (in declared-count-capped steps)
        // as it always did. The measured ladder: one face per byte fell
        // short on the Bunny at speed 1 (1.03 faces per byte), two on the
        // seeded grid at speed 5 (2.89), four on the seeded ribbon at speed
        // 5 (6.0), and eight on the same ribbon at speed 0, where the
        // valence coder reaches 11.4 faces per byte -- each undershoot
        // costing one whole-table reallocation. Sixteen covers every corpus
        // payload at every speed, with speed 0 the densest coding a Draco
        // encoder produces; no ratio can cover every stream, because a
        // degenerate symbol distribution makes faces-per-byte unbounded,
        // so this stays a measured dial.
        let input_face_bound = total_num_faces.min(in_buffer.remaining_size().saturating_mul(16));

        if actual_num_symbols == 0 {
            let corner_table = crate::corner_table::CornerTable::new(0);
            self.corner_table = Some(corner_table);
            self.data_to_corner_map = Some(Vec::new());
            return Ok(0);
        }

        let bitstream_version = in_buffer.bitstream_version();

        // For v < 2.2, start face configuration bits are stored as a raw bit buffer
        // (u64 size prefix + raw bits), NOT as rANS-encoded data.
        // For v >= 2.2, they use RAnsBitDecoder.
        let mut start_face_decoder = RAnsBitDecoder::new();
        let mut has_start_face_bits = false;
        let mut start_face_bits_legacy: Option<Vec<bool>> = None;
        // Pre-1.0 (bitstream < 2.2) valence streams carry a separate main traversal
        // symbol stream (region 1) that the standard path consumes via
        // `decode_symbol_stream`. The valence path skips that (`symbols = Vec::new()`),
        // so it must read region 1 here — otherwise the start-face region and the
        // per-context symbols below land on the wrong bytes. Its bits are replayed
        // for the "no active context" case in the valence decoder.
        #[cfg(any(
            feature = "edgebreaker_valence_decode",
            feature = "legacy_bitstream_decode"
        ))]
        let mut legacy_direct_symbol_bits: Option<Vec<bool>> = None;

        if bitstream_version < 0x0202 {
            // The valence (type 2) and predictive (type 1) traversals both consume
            // the main traversal symbol stream as region 1 (the standard path reads
            // it via decode_symbol_stream instead).
            #[cfg(any(
                feature = "edgebreaker_valence_decode",
                feature = "legacy_bitstream_decode"
            ))]
            if self.traversal_decoder_type == 1 || self.traversal_decoder_type == 2 {
                in_buffer.start_bit_decoding(true).map_err(|_| {
                    DracoError::general(
                        "Failed to start valence main-symbol bit decoding".to_string(),
                    )
                })?;
                // Each direct symbol is 1 or 3 bits, at most |num_symbols| of them.
                let cap = actual_num_symbols
                    .saturating_mul(3)
                    .min(in_buffer.remaining_size().saturating_mul(8));
                let mut bits = Vec::new();
                for _ in 0..cap {
                    match in_buffer.decode_least_significant_bits32(1) {
                        Ok(v) => bits.push(v != 0),
                        Err(_) => break,
                    }
                }
                in_buffer.end_bit_decoding();
                legacy_direct_symbol_bits = Some(bits);
            }

            // Read raw bit buffer for start faces (region 2 for valence streams;
            // the standard path already consumed its symbol stream, so this is its
            // first region).
            in_buffer.start_bit_decoding(true).map_err(|_| {
                DracoError::general("Failed to start start-face bit decoding".to_string())
            })?;
            // Pre-read a generous number of bits (one per component, max = num_symbols)
            // We read up to actual_num_symbols bits; unused ones are harmless
            let num_bits_to_read = actual_num_symbols.min(in_buffer.remaining_size() * 8);
            let mut bits = Vec::with_capacity(num_bits_to_read);
            for _ in 0..num_bits_to_read {
                match in_buffer.decode_least_significant_bits32(1) {
                    Ok(v) => bits.push(v != 0),
                    Err(_) => break,
                }
            }
            in_buffer.end_bit_decoding();
            start_face_bits_legacy = Some(bits);
        } else {
            has_start_face_bits = start_face_decoder.start_decoding(in_buffer);
        }

        // The declared face count bounds the traversal; the mesh itself is
        // sized below from the corner table the traversal actually produced.
        let mut connectivity_decoder = EdgebreakerConnectivityDecoder::try_new(
            total_num_faces as i32,
            max_num_vertices as i32,
        )?;

        // Choose traversal decoder based on the traversal_decoder_type read earlier.
        #[allow(unused_assignments)]
        let mut start_face_decoder_opt: Option<RAnsBitDecoder> = None;
        #[allow(unused_assignments)]
        let mut has_start_face_bits_flag = false;
        #[allow(unused_assignments)]
        let mut processed_connectivity_corners: Vec<u32> = Vec::new();

        // Valence and predictive modes both save the seam decoders to use after
        // connectivity (positioned between start faces and the per-context /
        // prediction streams).
        #[cfg(any(
            feature = "edgebreaker_valence_decode",
            feature = "legacy_bitstream_decode"
        ))]
        let mut legacy_seam_decoders: Vec<RAnsBitDecoder> = Vec::new();
        // As upstream, for every bitstream version: with attribute seams the
        // vertices a split symbol emptied stay as isolated slots instead of
        // being filled from the end of the table, and point ids follow that
        // sparser vertex order.
        let remove_invalid_vertices = num_attribute_data == 0;

        let num_vertices = if self.traversal_decoder_type == 1 {
            // Predictive mode (legacy, pre-0.10.0). Buffer order mirrors valence:
            // start faces (already read), attribute seams, then a split-symbol
            // count and the binary prediction stream (vs valence's contexts).
            #[cfg(not(feature = "legacy_bitstream_decode"))]
            {
                return Err(DracoError::general(
                    "Edgebreaker predictive traversal decode support is disabled".to_string(),
                ));
            }
            #[cfg(feature = "legacy_bitstream_decode")]
            {
                for _ in 0..num_attribute_data {
                    let mut seam_decoder = RAnsBitDecoder::new();
                    if !seam_decoder.start_decoding(in_buffer) {
                        return Err(DracoError::general(
                            "Failed to start attribute seam decoding for predictive".to_string(),
                        ));
                    }
                    legacy_seam_decoders.push(seam_decoder);
                }

                // Split-symbol count (raw int32 pre-2.0); already folded into
                // max_num_vertices, so read only to advance the buffer.
                if in_buffer.decode_u32().is_err() {
                    return Err(DracoError::general(
                        "Failed to read predictive split-symbol count".to_string(),
                    ));
                }
                // Binary prediction stream (whether each prediction was correct).
                let mut prediction_decoder = RAnsBitDecoder::new();
                if !prediction_decoder.start_decoding(in_buffer) {
                    return Err(DracoError::general(
                        "Failed to start predictive prediction stream".to_string(),
                    ));
                }

                let mut predictive_decoder = crate::mesh_edgebreaker_traversal_predictive_decoder::MeshEdgebreakerTraversalPredictiveDecoder::new(
                    start_face_decoder,
                    has_start_face_bits,
                    topology_split_data.to_vec(),
                    start_face_bits_legacy.take(),
                    legacy_direct_symbol_bits.take(),
                    prediction_decoder,
                    max_num_vertices,
                );

                let nv = connectivity_decoder.decode_connectivity(
                    actual_num_symbols as i32,
                    &mut predictive_decoder,
                    remove_invalid_vertices,
                    input_face_bound,
                )? as usize;

                has_start_face_bits_flag = predictive_decoder.has_start_face_bits;
                start_face_decoder_opt = Some(predictive_decoder.start_face_decoder);
                processed_connectivity_corners = predictive_decoder.processed_connectivity_corners;
                nv
            }
        } else if self.traversal_decoder_type == 2 {
            // Valence mode
            #[cfg(not(feature = "edgebreaker_valence_decode"))]
            {
                return Err(DracoError::general(
                    "Edgebreaker valence traversal decode support is disabled".to_string(),
                ));
            }
            #[cfg(feature = "edgebreaker_valence_decode")]
            {
                // For valence traversal, the buffer order is:
                // 1. Start face bits (already decoded above)
                // 2. Attribute seam decoders (need to skip past their size prefix to read context symbols)
                // 3. Context symbols
                //
                // Start attribute seam decoders to position buffer past them
                for _ in 0..num_attribute_data {
                    let mut seam_decoder = RAnsBitDecoder::new();
                    if !seam_decoder.start_decoding(in_buffer) {
                        return Err(DracoError::general(
                            "Failed to start attribute seam decoding for valence".to_string(),
                        ));
                    }
                    legacy_seam_decoders.push(seam_decoder);
                }

                let mut valence_decoder = crate::mesh_edgebreaker_traversal_valence_decoder::MeshEdgebreakerTraversalValenceDecoder::new(
                start_face_decoder,
                has_start_face_bits,
                topology_split_data.to_vec(),
                start_face_bits_legacy.take(),
                legacy_direct_symbol_bits.take(),
            );
                // Initialize contexts by reading counts/symbol arrays from the buffer
                valence_decoder
                    .init_from_buffer(
                        in_buffer,
                        max_num_vertices,
                        bitstream_version,
                        actual_num_symbols,
                    )
                    .map_err(|err| {
                        DracoError::general(format!(
                            "Failed to init valence traversal decoder: {err}"
                        ))
                    })?;

                let nv = connectivity_decoder.decode_connectivity(
                    actual_num_symbols as i32,
                    &mut valence_decoder,
                    remove_invalid_vertices,
                    input_face_bound,
                )? as usize;

                // Don't end seam decoders yet - we need to decode from them after corner table is built

                // Extract state we need after the decoder is consumed
                has_start_face_bits_flag = valence_decoder.has_start_face_bits;
                start_face_decoder_opt = Some(valence_decoder.start_face_decoder);
                processed_connectivity_corners = valence_decoder.processed_connectivity_corners;
                nv
            }
        } else {
            let mut traversal_decoder = InternalTraversalDecoder::new(
                symbols,
                topology_split_data,
                start_face_decoder,
                has_start_face_bits,
                start_face_bits_legacy.take(),
                max_num_vertices,
            );

            let nv = connectivity_decoder.decode_connectivity(
                actual_num_symbols as i32,
                &mut traversal_decoder,
                remove_invalid_vertices,
                input_face_bound,
            )? as usize;

            has_start_face_bits_flag = traversal_decoder.has_start_face_bits;
            start_face_decoder_opt = Some(traversal_decoder.start_face_decoder);
            processed_connectivity_corners = traversal_decoder.processed_connectivity_corners;
            nv
        };

        if has_start_face_bits_flag {
            if let Some(mut sfd) = start_face_decoder_opt {
                sfd.end_decoding();
            }
        }

        // Reverse the connectivity corner order to match the encoder-side
        // reversal applied before attribute sequencing.
        let mut processed = processed_connectivity_corners;
        processed.reverse();
        self.processed_connectivity_corners = processed;

        // Store the corner table and truncate to the actual vertex count
        let mut ct = connectivity_decoder.corner_table;
        ct.vertex_corners.truncate(num_vertices);
        // Size the mesh from what was decoded rather than from what the header
        // claimed, now that the two are known to agree.
        mesh.try_set_num_faces(ct.num_faces())?;
        connectivity_decoder.is_vert_hole.truncate(num_vertices);
        self.is_vert_hole = connectivity_decoder.is_vert_hole;

        // Every vertex's left-most corner is exactly `vertex_corners[v]` --
        // that is `left_most_corner`'s whole definition -- and the table was
        // just truncated to `num_vertices` above, so every `v` in this range
        // is in bounds by construction. A transform of the vec already in hand
        // answers the same question as a per-vertex call into the accessor,
        // without its bounds check or the sentinel's `u32::MAX` needing a
        // second encoding here: `CornerIndex`'s is already `u32::MAX`.
        self.vertex_to_corner_map = ct.vertex_corners.iter().map(|c| c.0).collect();

        self.corner_table = Some(ct);

        self.assign_points_to_corners(mesh)?;

        // Decode attribute seams.
        // For valence mode, we already started the seam decoders before reading context symbols
        // to properly position the buffer. Now we need to decode from them.
        self.attribute_seam_corners.clear();

        let uses_legacy_attribute_connectivity = bitstream_version < 0x0201;

        if self.traversal_decoder_type == 1 || self.traversal_decoder_type == 2 {
            // Valence/predictive mode - use the seam decoders we already started
            #[cfg(not(any(
                feature = "edgebreaker_valence_decode",
                feature = "legacy_bitstream_decode"
            )))]
            {
                return Err(DracoError::general(
                    "Edgebreaker valence traversal decode support is disabled".to_string(),
                ));
            }
            #[cfg(any(
                feature = "edgebreaker_valence_decode",
                feature = "legacy_bitstream_decode"
            ))]
            for mut seam_decoder in legacy_seam_decoders.into_iter() {
                let mut seam_corners = Vec::new();
                if let Some(ct) = &self.corner_table {
                    for f in 0..mesh.num_faces() {
                        for k in 0..3 {
                            let c = (f * 3 + k) as u32;
                            let opp = ct.opposite(CornerIndex(c));
                            if opp != crate::geometry_indices::INVALID_CORNER_INDEX {
                                let opp_face = (opp.0 / 3) as usize;
                                if uses_legacy_attribute_connectivity {
                                    if seam_decoder.decode_next_bit() {
                                        seam_corners.push(c);
                                    }
                                } else if f < opp_face && seam_decoder.decode_next_bit() {
                                    seam_corners.push(c);
                                }
                            } else {
                                seam_corners.push(c);
                            }
                        }
                    }
                }
                seam_decoder.end_decoding();
                self.attribute_seam_corners.push(seam_corners);
            }
        } else {
            // Non-valence mode - start seam decoders from buffer now
            for _ in 0..num_attribute_data {
                let mut seam_corners = Vec::new();
                let mut seam_decoder = RAnsBitDecoder::new();
                if !seam_decoder.start_decoding(in_buffer) {
                    return Err(DracoError::general(
                        "Failed to start seam decoding".to_string(),
                    ));
                }

                if let Some(ct) = &self.corner_table {
                    for f in 0..mesh.num_faces() {
                        for k in 0..3 {
                            let c = (f * 3 + k) as u32;
                            let opp = ct.opposite(CornerIndex(c));
                            if opp != crate::geometry_indices::INVALID_CORNER_INDEX {
                                let opp_face = (opp.0 / 3) as usize;
                                if uses_legacy_attribute_connectivity {
                                    if seam_decoder.decode_next_bit() {
                                        seam_corners.push(c);
                                    }
                                } else if f < opp_face && seam_decoder.decode_next_bit() {
                                    seam_corners.push(c);
                                }
                            } else {
                                seam_corners.push(c);
                            }
                        }
                    }
                }
                seam_decoder.end_decoding();
                self.attribute_seam_corners.push(seam_corners);
            }
        }

        Ok(mesh.num_faces())
    }

    pub fn decode_symbol_stream(
        in_buffer: &mut DecoderBuffer,
        num_symbols: usize,
    ) -> Result<Vec<u32>, DracoError> {
        if num_symbols == 0 {
            return Ok(Vec::new());
        }

        // Traversal symbols are stored as a size-prefixed bit sequence.
        in_buffer.start_bit_decoding(true).map_err(|_| {
            DracoError::general("Failed to start traversal symbol bit decoding".to_string())
        })?;

        // Symbols are stored as a raw bit sequence (>=1 bit each), so the count
        // cannot exceed the remaining bit budget. Cap the pre-reservation so a
        // malformed count cannot trigger a multi-gigabyte allocation.
        // Read from a local window over the bit sequence rather than through
        // the buffer's bit reader, whose offset is therefore left behind.
        // That is sound only because the sequence is size-prefixed:
        // `end_bit_decoding` then skips to the declared end and never reads
        // the offset.
        let data = in_buffer.bit_stream_slice();
        let total_bits = data.len().saturating_mul(8);
        let mut bit_offset = 0usize;
        let mut symbols = Vec::with_capacity(num_symbols.min(total_bits));
        for _ in 0..num_symbols {
            let byte_offset = bit_offset >> 3;
            let bit_shift = (bit_offset & 7) as u32;
            let raw = if let Some(chunk8) = data
                .get(byte_offset..)
                .and_then(|rest| rest.first_chunk::<8>())
            {
                u64::from_le_bytes(*chunk8) >> bit_shift
            } else {
                if bit_offset >= total_bits {
                    return Err(DracoError::general(
                        "Failed to read traversal symbol".to_string(),
                    ));
                }
                let mut v = 0u64;
                for (i, &b) in data[byte_offset..].iter().enumerate() {
                    v |= u64::from(b) << (i * 8);
                }
                v >> bit_shift
            };
            // A clear low bit is a one-bit C; a set one starts a three-bit
            // pattern. Both the length and the pattern are formed without a
            // branch on the symbol, which is as unpredictable as the mesh.
            let is_long = raw & 1;
            let length = 1 + 2 * is_long as usize;
            if bit_offset + length > total_bits {
                return Err(DracoError::general(
                    "Failed to read traversal symbol suffix".to_string(),
                ));
            }
            bit_offset += length;
            let pattern = raw & (is_long.wrapping_neg() & 7);
            symbols.push(TOPOLOGY_PATTERN_TO_SYMBOL[pattern as usize]);
        }

        // Skip to the end of the traversal symbol bit sequence so subsequent data
        // (start faces, seams) is aligned.
        in_buffer.end_bit_decoding();

        Ok(symbols)
    }

    fn assign_points_to_corners(&mut self, mesh: &mut Mesh) -> Result<(), DracoError> {
        // Matches C++ MeshEdgebreakerDecoderImpl::AssignPointsToCorners for the
        // `attribute_data_.empty()` branch: without attribute seams, a corner
        // table vertex index is a point index outright, so the whole mesh can
        // be read out of the table directly, one face at a time, in whatever
        // order is convenient -- discovery order plays no part here, and no
        // discovery-order traversal is needed to compute it. C++'s own source
        // confirms the shortcut is exact, not an approximation -- it is the
        // same branch, verbatim.
        //
        // `data_to_corner_map` has no reader in this crate: its only setter,
        // here, would be the sole thing a discovery-order walk could feed,
        // and `take_data_to_corner_map`'s one call site stores the result and
        // never looks at it again.
        let corner_table = self.corner_table.as_ref().ok_or(DracoError::general(
            "Corner table not initialized".to_string(),
        ))?;

        // `is_index_consistent`, in two halves: the opposite map here, and
        // the corner-to-vertex map while the copy below streams it anyway.
        // The attribute traversal that follows indexes per-vertex and
        // per-face arrays by table-derived ids and relies on this check
        // (`already_validated`), so an inconsistent table is still rejected
        // before anything reads the mesh; only the faces written on the way
        // to that error differ.
        if !corner_table.opposites_are_consistent() {
            return Err(inconsistent_corner_table());
        }

        let num_vertices = corner_table.num_vertices();

        // Map corner table vertices to mesh face point indices.
        // In C++: face[c] = corner_table_->Vertex(start_corner + c).value()
        // Mesh point index == corner table vertex index (not data_id!).
        //
        // `vertex(c0)`, `vertex_after(c0)` and `vertex_before(c0)` for a
        // first corner are the map's entries `3f`, `3f + 1` and `3f + 2` in
        // that order, so the whole loop is one copy -- see
        // `Mesh::set_faces_from_corner_vertices`.
        if !mesh
            .set_faces_from_corner_vertices_below(&corner_table.corner_to_vertex_map, num_vertices)
        {
            return Err(inconsistent_corner_table());
        }
        mesh.set_num_points(num_vertices);

        Ok(())
    }
}

fn inconsistent_corner_table() -> DracoError {
    DracoError::general("Inconsistent corner table for attribute traversal".to_string())
}

struct InternalTraversalDecoder<'a> {
    symbols: &'a [u32],
    symbol_index: usize,
    topology_split_data: &'a [TopologySplitEventData],
    /// Index pointing to the next event to check (counts down from len to 0).
    /// Unlike C++ which pops from the back, we track position from the end.
    split_event_remaining: usize,
    start_face_decoder: RAnsBitDecoder<'a>,
    has_start_face_bits: bool,
    /// For v < 2.2: pre-read start face configuration bits (raw bit buffer).
    /// When present, these are used instead of the RAnsBitDecoder.
    start_face_bits_legacy: Option<Vec<bool>>,
    start_face_bits_legacy_index: usize,
    processed_connectivity_corners: Vec<u32>,
}

impl<'a> InternalTraversalDecoder<'a> {
    fn new(
        symbols: &'a [u32],
        topology_split_data: &'a [TopologySplitEventData],
        start_face_decoder: RAnsBitDecoder<'a>,
        has_start_face_bits: bool,
        start_face_bits_legacy: Option<Vec<bool>>,
        _max_num_vertices: usize,
    ) -> Self {
        Self {
            symbols,
            symbol_index: 0,
            topology_split_data,
            split_event_remaining: topology_split_data.len(),
            start_face_decoder,
            has_start_face_bits,
            start_face_bits_legacy,
            start_face_bits_legacy_index: 0,
            processed_connectivity_corners: Vec::new(),
        }
    }
}

impl<'a> EdgebreakerTraversalDecoder for InternalTraversalDecoder<'a> {
    fn reserve_traversal_order(&mut self, faces: usize) {
        self.processed_connectivity_corners.reserve(faces);
    }

    fn decode_symbol(&mut self) -> Result<u32, DracoError> {
        let val = *self
            .symbols
            .get(self.symbol_index)
            .ok_or_else(|| DracoError::general("Traversal symbol stream exhausted".to_string()))?;
        self.symbol_index += 1;
        Ok(val)
    }

    fn decode_start_face_configuration(&mut self) -> bool {
        // For v < 2.2: use pre-read raw bit buffer
        if let Some(ref bits) = self.start_face_bits_legacy {
            let idx = self.start_face_bits_legacy_index;
            self.start_face_bits_legacy_index += 1;
            return bits.get(idx).copied().unwrap_or(true);
        }
        // For v >= 2.2: use RAnsBitDecoder
        if self.has_start_face_bits {
            self.start_face_decoder.decode_next_bit()
        } else {
            true
        }
    }

    fn merge_vertices(&mut self, _p: VertexIndex, _n: VertexIndex) {
        // Points are logically merged in CT.
    }

    fn is_topology_split(&mut self, encoder_symbol_id: i32) -> Option<(EdgeFaceName, i32)> {
        // C++ checks from the back of the list (highest source_symbol_id first) and pops.
        // Events are sorted in ascending order by source_symbol_id.
        // We use split_event_remaining to track how many events are left (counting from end).
        if self.split_event_remaining > 0 {
            let event = &self.topology_split_data[self.split_event_remaining - 1];
            if event.source_symbol_id == encoder_symbol_id as u32 {
                // Found a match - consume this event (like C++ pop_back)
                self.split_event_remaining -= 1;
                return Some((event.source_edge, event.split_symbol_id as i32));
            } else if event.source_symbol_id > encoder_symbol_id as u32 {
                // This event's source_symbol_id is higher than what we're looking for.
                // Since encoder_symbol_id decreases, and we haven't matched, something's wrong.
                // Return invalid to signal an error (matching C++ behavior).
                return Some((EdgeFaceName::LeftFaceEdge, -1));
            }
            // event.source_symbol_id < encoder_symbol_id, we haven't reached this event yet
        }
        None
    }

    fn on_vertex_created(&mut self, _vertex: VertexIndex, _symbol_id: i32, _corner_index: i32) {
        // Connectivity reconstruction vertex creation - not attribute traversal order.
        // Don't log to test_event_log as this is a different phase than encoder's DFS traversal.
    }

    fn on_vertices_swapped(&mut self, _v1: VertexIndex, _v2: VertexIndex) {}

    fn on_start_face_decoded(&mut self, corner: CornerIndex) {
        // This corresponds to decoder init-corners / start-face handling, not the
        // per-face traversal order used for attribute sequencing.
        let _ = corner;
    }

    fn on_split_symbol_decoded(&mut self, corner: CornerIndex) {
        // Split symbol event bookkeeping is separate from the per-face traversal order.
        let _ = corner;
    }

    fn new_active_corner_reached(&mut self, corner: CornerIndex, _corner_table: &CornerTable) {
        // Matches C++ MeshEdgebreakerDecoderImpl::processed_connectivity_corners_:
        // store corners in the order they were visited during connectivity decoding.
        self.processed_connectivity_corners.push(corner.0);
    }
}

#[cfg(all(test, not(feature = "legacy_bitstream_decode")))]
mod tests {
    use super::*;

    // Predictive (type-1) traversal is supported when legacy_bitstream_decode is
    // enabled; the explicit rejection only applies without that feature.
    #[test]
    fn predictive_traversal_type_is_rejected_explicitly() {
        let mut buffer = DecoderBuffer::new(&[1]);
        let mut decoder = MeshEdgebreakerDecoder::new();
        let mut mesh = Mesh::new();

        let err = decoder
            .decode_connectivity(&mut buffer, &mut mesh)
            .expect_err("predictive traversal should be rejected before payload decode");

        assert_eq!(
            err,
            DracoError::unsupported_feature(
                "Edgebreaker predictive traversal decode is not supported".to_string()
            )
        );
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    fn append_varint(bytes: &mut Vec<u8>, mut value: u64) {
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
            }
            bytes.push(byte);
            if value == 0 {
                break;
            }
        }
    }

    #[test]
    fn legacy_topology_split_count_cannot_exceed_face_count() {
        let bytes = 2u32.to_le_bytes();
        let mut buffer = DecoderBuffer::new(&bytes);
        buffer.set_version(1, 1);

        let err =
            MeshEdgebreakerDecoder::decode_hole_and_topology_split_events(&mut buffer, 0x0101, 1)
                .expect_err("split events must be bounded by face count");

        assert_eq!(
            err,
            DracoError::general("Topology split count exceeds face count".to_string())
        );
    }

    #[test]
    fn inline_topology_split_count_cannot_exceed_face_count() {
        let mut bytes = Vec::new();
        append_varint(&mut bytes, 2);
        let mut buffer = DecoderBuffer::new(&bytes);
        buffer.set_version(2, 2);

        let err =
            MeshEdgebreakerDecoder::decode_topology_split_events_inline(&mut buffer, 0x0202, 1)
                .expect_err("split events must be bounded by face count");

        assert_eq!(
            err,
            DracoError::general("Topology split count exceeds face count".to_string())
        );
    }
}
