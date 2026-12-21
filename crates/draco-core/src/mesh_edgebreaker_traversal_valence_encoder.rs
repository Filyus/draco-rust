//! Valence-based EdgeBreaker traversal encoder.
//!
//! Encode-side counterpart of the valence traversal decoder: orders and codes
//! EdgeBreaker symbols using per-vertex valence context for better compression.
//! Port of Draco's `mesh_edgebreaker_traversal_valence_encoder.h`.

use crate::corner_table::CornerTable;
use crate::encoder_buffer::EncoderBuffer;
use crate::geometry_indices::{CornerIndex, VertexIndex, INVALID_CORNER_INDEX};
use crate::mesh_edgebreaker_shared::EdgebreakerSymbol;
use crate::status::Status;

pub struct MeshEdgebreakerTraversalValenceEncoder {
    vertex_valences: Vec<i32>,
    corner_to_vertex_map: Vec<VertexIndex>,
    prev_symbol: i32,
    last_corner: CornerIndex,
    num_symbols: usize,
    min_valence: i32,
    max_valence: i32,
    context_symbols: Vec<Vec<u32>>,
}

impl Default for MeshEdgebreakerTraversalValenceEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshEdgebreakerTraversalValenceEncoder {
    pub fn new() -> Self {
        Self {
            vertex_valences: Vec::new(),
            corner_to_vertex_map: Vec::new(),
            prev_symbol: -1,
            last_corner: INVALID_CORNER_INDEX,
            num_symbols: 0,
            min_valence: 2,
            max_valence: 7,
            context_symbols: Vec::new(),
        }
    }

    pub fn init(&mut self, corner_table: &CornerTable) {
        self.min_valence = 2;
        self.max_valence = 7;

        // Initialize valences of all vertices.
        self.vertex_valences.resize(corner_table.num_vertices(), 0);
        for i in 0..corner_table.num_vertices() {
            self.vertex_valences[i] = corner_table.valence(VertexIndex(i as u32));
        }

        // Replicate the corner to vertex map from the corner table.
        self.corner_to_vertex_map
            .resize(corner_table.num_corners(), VertexIndex(0));
        for i in 0..corner_table.num_corners() {
            self.corner_to_vertex_map[i] = corner_table.vertex(CornerIndex(i as u32));
        }

        let num_unique_valences = (self.max_valence - self.min_valence + 1) as usize;
        self.context_symbols = vec![Vec::new(); num_unique_valences];
    }

    pub(crate) fn try_init(&mut self, corner_table: &CornerTable) -> crate::status::Status {
        self.init(corner_table);
        if self.vertex_valences.contains(&-1) {
            return Err(crate::status::DracoError::general(
                "Invalid vertex valence".to_string(),
            ));
        }
        Ok(())
    }

    pub fn new_corner_reached(&mut self, corner: CornerIndex) {
        self.last_corner = corner;
    }

    pub fn encode_symbol(
        &mut self,
        symbol: EdgebreakerSymbol,
        corner_table: &CornerTable,
        visited_faces: &[bool],
    ) {
        self.num_symbols += 1;

        // C++:
        // const CornerIndex next = corner_table_->Next(last_corner_);
        // const CornerIndex prev = corner_table_->Previous(last_corner_);
        let next = corner_table.next(self.last_corner);
        let prev = corner_table.previous(self.last_corner);

        // Get valence on the tip corner of the active edge
        let active_vertex_idx = self.corner_to_vertex_map[next.0 as usize].0 as usize;
        let active_valence = self.vertex_valences[active_vertex_idx];

        match symbol {
            EdgebreakerSymbol::Center | EdgebreakerSymbol::Split => {
                // TOPOLOGY_C, TOPOLOGY_S
                self.vertex_valences[self.corner_to_vertex_map[next.0 as usize].0 as usize] -= 1;
                self.vertex_valences[self.corner_to_vertex_map[prev.0 as usize].0 as usize] -= 1;

                if symbol == EdgebreakerSymbol::Split {
                    // Whenever we reach a split symbol, we need to split the vertex into
                    // two and attach all corners on the left and right sides of the split
                    // vertex to the respective vertices.

                    // Count left faces
                    let mut num_left_faces = 0;
                    let mut act_c = corner_table.opposite(prev);
                    while act_c != INVALID_CORNER_INDEX {
                        if visited_faces[corner_table.face(act_c).0 as usize] {
                            break;
                        }
                        num_left_faces += 1;
                        act_c = corner_table.opposite(corner_table.next(act_c));
                    }

                    let last_corner_v_idx =
                        self.corner_to_vertex_map[self.last_corner.0 as usize].0 as usize;
                    self.vertex_valences[last_corner_v_idx] = num_left_faces + 1;

                    // Create new vertex for right side
                    let new_vert_id = VertexIndex(self.vertex_valences.len() as u32);
                    let mut num_right_faces = 0;

                    act_c = corner_table.opposite(next);
                    while act_c != INVALID_CORNER_INDEX {
                        if visited_faces[corner_table.face(act_c).0 as usize] {
                            break;
                        }
                        num_right_faces += 1;
                        // Map corners on the right side to the newly created vertex.
                        // map_[Next(act_c)] = new_vert_id
                        let next_act_c = corner_table.next(act_c);
                        self.corner_to_vertex_map[next_act_c.0 as usize] = new_vert_id;

                        act_c = corner_table.opposite(corner_table.previous(act_c));
                    }
                    self.vertex_valences.push(num_right_faces + 1);
                }
            }
            EdgebreakerSymbol::Right => {
                // TOPOLOGY_R
                self.vertex_valences
                    [self.corner_to_vertex_map[self.last_corner.0 as usize].0 as usize] -= 1;
                self.vertex_valences[self.corner_to_vertex_map[next.0 as usize].0 as usize] -= 1;
                self.vertex_valences[self.corner_to_vertex_map[prev.0 as usize].0 as usize] -= 2;
            }
            EdgebreakerSymbol::Left => {
                // TOPOLOGY_L
                self.vertex_valences
                    [self.corner_to_vertex_map[self.last_corner.0 as usize].0 as usize] -= 1;
                self.vertex_valences[self.corner_to_vertex_map[next.0 as usize].0 as usize] -= 2;
                self.vertex_valences[self.corner_to_vertex_map[prev.0 as usize].0 as usize] -= 1;
            }
            EdgebreakerSymbol::End => {
                // TOPOLOGY_E
                self.vertex_valences
                    [self.corner_to_vertex_map[self.last_corner.0 as usize].0 as usize] -= 2;
                self.vertex_valences[self.corner_to_vertex_map[next.0 as usize].0 as usize] -= 2;
                self.vertex_valences[self.corner_to_vertex_map[prev.0 as usize].0 as usize] -= 2;
            }
            // C, S, L, R and E are the whole traversal; the arm is here for
            // exhaustiveness over the symbol type, not for a case that occurs.
            _ => {}
        }

        if self.prev_symbol != -1 {
            let clamped_valence = if active_valence < self.min_valence {
                self.min_valence
            } else if active_valence > self.max_valence {
                self.max_valence
            } else {
                active_valence
            };

            let context = (clamped_valence - self.min_valence) as usize;
            let sym_id = self.prev_symbol as u32;
            self.context_symbols[context].push(sym_id);
        }

        self.prev_symbol = symbol as i32;
    }

    pub fn num_encoded_symbols(&self) -> usize {
        self.num_symbols
    }

    pub fn done(&self, out_buffer: &mut EncoderBuffer, compression_level: i32) -> Status {
        // Store the contexts.
        for symbols in &self.context_symbols {
            out_buffer.encode_varint(symbols.len() as u64);
            if !symbols.is_empty() {
                // Upstream calls `EncodeSymbols` with no options here, which
                // leaves it at `kDefaultSymbolCodingCompressionLevel` -- seven.
                // Both callers pass that same seven rather than the level the
                // encoder was configured with, because this block has to match
                // C++ byte for byte and C++ never varies it.
                let options = crate::symbol_encoding::SymbolEncodingOptions { compression_level };
                crate::symbol_encoding::encode_symbols(symbols, 1, &options, out_buffer)
                    .map_err(|err| err.context("Failed to encode valence symbols"))?;
            }
        }
        Ok(())
    }
}
