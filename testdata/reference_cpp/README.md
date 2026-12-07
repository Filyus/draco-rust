# Historical C++ encoder output

The initial import (`30739bd7`) added the cube and sphere streams for speeds
0 through 10. It did not record the encoder revision or a reproducible command.
There are three distinct cube streams and seven distinct sphere streams. The
repeated streams retain their original speed labels for the benchmark matrix.

The `decode_fingerprint` test compares geometry decoded from all 22 files by
Rust and by the C++ decoder pinned in [COMPATIBILITY.md](../../COMPATIBILITY.md).
The files are also inputs to decode benchmarks. Current encoder parity is
checked separately by running both encoders on the same inputs in
`parity_encode_bytes`.
