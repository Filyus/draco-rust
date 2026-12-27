//! A zero run in a symbol table that ends past `u32::MAX`.
//!
//! Only a 32-bit `usize` can overflow there, so this is empty elsewhere. Run it
//! with `cargo test --target wasm32-wasip1 --test rans_zero_run_32bit_test` and
//! a WASI runner. It is a file of its own because the unit tests of the crate
//! hold constants that a 32-bit `usize` cannot.
#![cfg(all(target_pointer_width = "32", feature = "decoder"))]

use draco_core::decoder_buffer::DecoderBuffer;
use draco_core::rans_symbol_decoder::RAnsSymbolDecoder;

/// The run must be refused, not wrap to the start of the table. It takes 64 MiB
/// of input to declare so many symbols.
#[test]
fn a_zero_run_may_not_wrap_past_the_last_u32() {
    // Token 3 with the longest run, 64 symbols that do not occur.
    const LONGEST_RUN: u8 = 63 << 2 | 3;
    let mut bytes = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
    // Runs up to symbol 2^32 - 64, one that occurs, and one run more.
    bytes.resize(bytes.len() + (1 << 26) - 1, LONGEST_RUN);
    bytes.extend([4, LONGEST_RUN]);
    let mut buffer = DecoderBuffer::new(&bytes);
    buffer.set_version(2, 2);
    assert!(!RAnsSymbolDecoder::new(12).create(&mut buffer));
}
