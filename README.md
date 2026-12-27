# draco-rust against C++ Draco, by system

C++ time over Rust time, so above `1x` Rust is faster. A figure is the median over the cells of that part of one `tools/perf-suite` run; with several runs it is their median, with the range across them. Each row shows the runs of the newest commit measured there.

Read the ratios and not the times: GitHub's machines are shared, and two runs may land on different processors.

## Encode

| system | C++ compiler | processor | Synthetic, speeds 0-9 | Synthetic, speed 10 | Real models | Large sequential | Point clouds |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| github-linux-arm64-clang | Clang 18.1.3 | Neoverse-N2 | `1.43x` | `2.24x` | `1.39x` | `2.68x` | `2.52x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-N2 | `1.36x` | `1.71x` | `1.32x` | `2.30x` | `2.34x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `1.35x` | `1.82x` | `1.34x` | `2.69x` | `2.59x` |
| github-linux-x64-gcc | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `1.47x` | `1.52x` | `1.43x` | `2.32x` | `2.37x` |
| github-macos-arm64-clang | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `1.62x` | `2.17x` | `1.56x` | `2.94x` | `2.63x` |
| github-macos-x64-clang | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `1.39x` | `2.18x` | `1.36x` | `3.07x` | `2.69x` |
| github-windows-arm64-msvc | MSVC 19.52.37032.0 | Cobalt 100 | `1.69x` | `2.53x` | `1.50x` | `3.62x` | `2.39x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `2.07x` | `3.15x` | `1.70x` | `4.29x` | `2.58x` |

## Decode

| system | C++ compiler | processor | Synthetic, speeds 0-9 | Synthetic, speed 10 | Real models | Large sequential | Point clouds |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| github-linux-arm64-clang | Clang 18.1.3 | Neoverse-N2 | `1.02x` | `1.69x` | `1.13x` | `2.84x` | `1.84x` |
| github-linux-arm64-gcc | gcc 13.3.0 | Neoverse-N2 | `0.96x` | `1.46x` | `1.05x` | `1.76x` | `2.08x` |
| github-linux-x64-clang | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `1.08x` | `2.06x` | `1.17x` | `2.41x` | `2.55x` |
| github-linux-x64-gcc | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `1.11x` | `1.84x` | `1.18x` | `1.91x` | `2.24x` |
| github-macos-arm64-clang | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `1.14x` | `1.63x` | `1.19x` | `2.42x` | `2.02x` |
| github-macos-x64-clang | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `1.05x` | `2.20x` | `1.16x` | `2.47x` | `2.51x` |
| github-windows-arm64-msvc | MSVC 19.52.37032.0 | Cobalt 100 | `1.35x` | `2.45x` | `1.37x` | `2.79x` | `1.63x` |
| github-windows-x64-msvc | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `1.30x` | `1.82x` | `1.38x` | `2.12x` | `2.39x` |

## Systems

| system | C++ compiler | processor | C++ flags | commit | last run | runs | cells with different output |
| --- | --- | --- | --- | --- | --- | ---: | ---: |
| github-linux-arm64-clang: Ubuntu 24.04.5 LTS aarch64 | Clang 18.1.3 | Neoverse-N2 | `-O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-linux-arm64-gcc: Ubuntu 24.04.5 LTS aarch64 | gcc 13.3.0 | Neoverse-N2 | `-O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-linux-x64-clang: Ubuntu 24.04.5 LTS x86_64 | Clang 18.1.3 | AMD EPYC 7763 64-Core Processor | `-march=x86-64 -O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-linux-x64-gcc: Ubuntu 24.04.5 LTS x86_64 | gcc 13.3.0 | AMD EPYC 9V74 80-Core Processor | `-march=x86-64 -O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-macos-arm64-clang: macOS 15.8.3 aarch64 | AppleClang 17.0.0.17000013 | Apple M1 (Virtual) | `-O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-macos-x64-clang: macOS 15.8.3 x86_64 | AppleClang 17.0.0.17000013 | Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz | `-O3 -DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-windows-arm64-msvc: Microsoft Windows [Version 10.0.26200.10251] aarch64 | MSVC 19.52.37032.0 | Cobalt 100 | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
| github-windows-x64-msvc: Microsoft Windows [Version 10.0.26100.34034] x86_64 | MSVC 19.52.37032.0 | INTEL(R) XEON(R) PLATINUM 8573C | `/DWIN32 /D_WINDOWS /W3 /GR /EHsc /MD /O2 /Ob2 /DNDEBUG` | `6a368f4a` | 2026-12-27 | 1 | 0 |
