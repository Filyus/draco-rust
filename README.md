# draco-rust against C++ Draco, by system

C++ time over Rust time, so above `1x` Rust is faster. A figure is the median over the cells of that part of one `tools/perf-suite` run; with several runs it is their median, with the range across them. Each row shows the runs of the newest commit measured there.

C++ Draco is its own ordinary CMake Release build, without link-time optimization. Rust is this repository's release profile, which has it (`lto = "fat"`, one codegen unit).

Read the ratios and not the times: GitHub's machines are shared, and two runs may land on different processors.

## Encode

| system | C++ compiler | processor | Synthetic, speeds 0-9 | Synthetic, speed 10 | Real models | Large sequential | Point clouds |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| github-linux-arm64-clang | Clang 18.1.3 | Neoverse-N2 | `1.46x` | `2.25x` | `1.38x` | `2.66x` | `2.53x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-N2 | `1.37x` | `1.74x` | `1.32x` | `2.34x` | `2.33x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-V3 | `1.43x` | `1.77x` | `1.44x` | `2.19x` | `2.42x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `1.35x` | `1.82x` | `1.34x` | `2.69x` | `2.59x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 9V74 80-Core Processor | `1.53x` | `2.12x` | `1.48x` | `2.71x` | `2.60x` |
| github-linux-x64-gcc | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `1.47x` | `1.52x` | `1.43x` | `2.32x` | `2.37x` |
| github-linux-x64-clang | Clang 18.1.3 | INTEL(R) XEON(R) PLATINUM 8573C | `1.58x` | `2.42x` | `1.41x` | `2.73x` | `2.71x` |
| github-linux-x64-gcc | gcc 13.3.0 | INTEL(R) XEON(R) PLATINUM 8573C | `1.58x` | `1.70x` | `1.43x` | `2.38x` | `2.68x` |
| github-linux-x64-gcc | gcc 13.3.0 | Intel(R) Xeon(R) 6975P-C | `1.59x` | `1.60x` | `1.42x` | `2.32x` | `2.69x` |
| github-macos-arm64-clang | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `1.63x` | `2.17x` | `1.53x` | `2.86x` | `2.65x` |
| github-macos-x64-clang | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `1.40x` | `2.19x` | `1.41x` | `3.21x` | `2.72x` |
| github-windows-arm64-msvc | MSVC 19.52.37032.0 | Cobalt 100 | `1.71x` | `2.49x` | `1.50x` | `3.63x` | `2.49x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | AMD EPYC 7763 64-Core Processor | `1.78x` | `2.59x` | `1.65x` | `4.75x` | `2.39x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `2.07x` | `3.15x` | `1.70x` | `4.29x` | `2.58x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | Intel(R) Xeon(R) 6973P-C | `2.01x` | `2.85x` | `1.68x` | `3.36x` | `2.48x` |

## Decode

| system | C++ compiler | processor | Synthetic, speeds 0-9 | Synthetic, speed 10 | Real models | Large sequential | Point clouds |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| github-linux-arm64-clang | Clang 18.1.3 | Neoverse-N2 | `1.01x` | `1.68x` | `1.12x` | `2.80x` | `1.84x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-N2 | `0.94x` | `1.45x` | `1.05x` | `1.76x` | `2.08x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-V3 | `1.02x` | `1.59x` | `1.11x` | `2.02x` | `2.29x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `1.08x` | `2.06x` | `1.17x` | `2.41x` | `2.55x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 9V74 80-Core Processor | `1.13x` | `2.07x` | `1.22x` | `2.62x` | `2.06x` |
| github-linux-x64-gcc | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `1.11x` | `1.84x` | `1.18x` | `1.91x` | `2.24x` |
| github-linux-x64-clang | Clang 18.1.3 | INTEL(R) XEON(R) PLATINUM 8573C | `1.11x` | `1.90x` | `1.17x` | `2.38x` | `2.38x` |
| github-linux-x64-gcc | gcc 13.3.0 | INTEL(R) XEON(R) PLATINUM 8573C | `1.36x` | `2.95x` | `1.34x` | `2.73x` | `3.26x` |
| github-linux-x64-gcc | gcc 13.3.0 | Intel(R) Xeon(R) 6975P-C | `1.37x` | `3.03x` | `1.30x` | `2.61x` | `3.35x` |
| github-macos-arm64-clang | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `1.13x` | `1.61x` | `1.19x` | `2.31x` | `2.00x` |
| github-macos-x64-clang | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `1.03x` | `2.23x` | `1.14x` | `2.40x` | `2.47x` |
| github-windows-arm64-msvc | MSVC 19.52.37032.0 | Cobalt 100 | `1.34x` | `2.33x` | `1.36x` | `2.75x` | `1.67x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | AMD EPYC 7763 64-Core Processor | `1.33x` | `1.99x` | `1.46x` | `2.17x` | `2.22x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `1.30x` | `1.82x` | `1.38x` | `2.12x` | `2.39x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | Intel(R) Xeon(R) 6973P-C | `1.30x` | `1.91x` | `1.38x` | `2.08x` | `2.35x` |

## Systems

| system | C++ compiler | processor | C++ flags | Rust | commit | last run | runs | cells with different output |
| --- | --- | --- | --- | --- | --- | --- | ---: | ---: |
| github-linux-arm64-clang: Ubuntu 24.04.5 LTS aarch64 | Clang 18.1.3 | Neoverse-N2 | `-O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-linux-arm64-gcc: Ubuntu 24.04.5 LTS aarch64 | gcc 13.3.0 | Neoverse-N2 | `-O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-linux-arm64-gcc: Ubuntu 24.04.5 LTS aarch64 | gcc 13.3.0 | Neoverse-V3 | `-O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6c4c8962` | 2026-12-27 | 1 | 0 |
| github-linux-x64-clang: Ubuntu 24.04.5 LTS x86_64 | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-linux-x64-clang: Ubuntu 24.04.5 LTS x86_64 | Clang 18.1.3 | AMD EPYC 9V74 80-Core Processor | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6c4c8962` | 2026-12-27 | 1 | 0 |
| github-linux-x64-gcc: Ubuntu 24.04.5 LTS x86_64 | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-linux-x64-clang: Ubuntu 24.04.5 LTS x86_64 | Clang 18.1.3 | INTEL(R) XEON(R) PLATINUM 8573C | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-linux-x64-gcc: Ubuntu 24.04.5 LTS x86_64 | gcc 13.3.0 | INTEL(R) XEON(R) PLATINUM 8573C | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6c4c8962` | 2026-12-27 | 1 | 0 |
| github-linux-x64-gcc: Ubuntu 24.04.5 LTS x86_64 | gcc 13.3.0 | Intel(R) Xeon(R) 6975P-C | `-march=x86-64 -O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-macos-arm64-clang: macOS 15.8.3 aarch64 | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `-O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-macos-x64-clang: macOS 15.8.3 x86_64 | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `-O3 -DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-windows-arm64-msvc: Microsoft Windows [Version 10.0.26200.10251] aarch64 | MSVC 19.52.37032.0 | Cobalt 100 | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-windows-x64-msvc: Microsoft Windows [Version 10.0.26100.34034] x86_64 | MSVC 19.52.37032.0 | AMD EPYC 7763 64-Core Processor | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `4bb4cf8f` | 2026-12-27 | 1 | 0 |
| github-windows-x64-msvc: Microsoft Windows [Version 10.0.26100.34034] x86_64 | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-windows-x64-msvc: Microsoft Windows [Version 10.0.26100.34034] x86_64 | MSVC 19.52.37032.0 | Intel(R) Xeon(R) 6973P-C | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | rustc 1.101.0 (4fe83d837 2026-12-22) | `6c4c8962` | 2026-12-27 | 1 | 0 |
