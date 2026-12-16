//! Paired timing of a C++ call against its Rust counterpart.
//!
//! A cell that times each side once, or averages a few calls of a few tens
//! of microseconds, reads the timer's and the scheduler's noise as much as the
//! code: two runs of the same build have disagreed by 10-20% on such cells.
//! [`paired`] takes the noise out the way a careful hand measurement does:
//!
//! - both sides are warmed up for a batch's worth of time first, so neither is
//!   timed cold -- a single call leaves a small cell still speeding up over
//!   the first rounds;
//! - each sample is a batch long enough (`min_batch_us`) that one timer tick
//!   or one interruption is a small part of it;
//! - the two sides alternate, and the order flips every round, so a clock
//!   change during the run lands on both;
//! - the result is the median of the rounds, with the interquartile range of
//!   the per-round ratios beside it. Not the full range: a round now and then
//!   runs far slower on one side (the C++ encoder of the larger meshes is
//!   bimodal, 18.5 or 26 ms), which the median already ignores and a min..max
//!   would report as the cell's noise.

/// Microseconds per repetition over the rounds of one side, or a ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub median: f64,
    pub min: f64,
    pub max: f64,
    /// The lower and upper quartile.
    pub q1: f64,
    pub q3: f64,
}

impl Spread {
    /// The median of an even count is the mean of the two middle samples, so
    /// it lies between the quartiles as an odd count's middle sample does.
    fn of(mut samples: Vec<f64>) -> Spread {
        samples.sort_by(f64::total_cmp);
        let last = samples.len() - 1;
        Spread {
            median: (samples[last / 2] + samples[samples.len() / 2]) / 2.0,
            min: samples[0],
            max: samples[last],
            q1: samples[last / 4],
            q3: samples[last - last / 4],
        }
    }
}

/// Both sides of one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paired {
    pub cpp: Spread,
    pub rust: Spread,
    /// C++ time over Rust time within each round: the two samples of a round
    /// ran back to back, so a clock change between rounds cancels in it.
    pub round_ratio: Spread,
}

impl Paired {
    /// C++ time over Rust time, above 1 favoring Rust: the median of the
    /// rounds' own ratios, so it always lies inside their quartiles. The ratio
    /// of the two sides' medians need not -- each median may come from a
    /// different round -- and printed beside those quartiles it can fall
    /// outside them.
    pub fn ratio(&self) -> f64 {
        self.round_ratio.median
    }
}

/// The default batch: long enough for a microsecond timer to be a tenth of a
/// percent of a sample, short enough that small meshes still finish fast.
pub const MIN_BATCH_US: f64 = 2_000.0;

/// The default round count: even, so each side runs first in half the rounds
/// (with an odd count one side leads once more, and whatever the second slot
/// gains or loses lands on the ratio unevenly), and enough that the quartiles
/// are not the extremes.
pub const ROUNDS: usize = 10;

/// How many repetitions make one batch of at least `min_batch_us`, given one
/// repetition took `one_us`. Capped so a call the timer reads as zero cannot
/// ask for an unbounded batch.
pub fn batch_size(one_us: f64, min_batch_us: f64) -> u32 {
    if one_us <= 0.0 {
        return 10_000;
    }
    (min_batch_us / one_us).ceil().clamp(1.0, 10_000.0) as u32
}

/// Batches of `k` until they add up to `min_us`, at least one batch and at
/// most 10,000 total calls (rounded up to a whole batch); returns the fastest
/// per-call time, the one closest to the steady state. `call(k)` returns
/// microseconds per call, as in [`paired`].
fn warm_up(min_us: f64, k: u32, mut call: impl FnMut(u32) -> Option<f64>) -> Option<f64> {
    let max_batches = 10_000u32.div_ceil(k.max(1)).max(1);
    let (mut spent, mut fastest) = (0.0, f64::INFINITY);
    for _ in 0..max_batches {
        let one = call(k)?;
        fastest = fastest.min(one);
        spent += one * f64::from(k);
        if spent >= min_us {
            break;
        }
    }
    Some(fastest)
}

/// Times `cpp` against `rust` over `rounds` alternating rounds.
///
/// Each closure runs `k` repetitions of its side and returns the microseconds
/// of one repetition (averaged over the `k`), timing only the region the two
/// sides share; `cpp` returns `None` when the bridge call fails, which fails
/// the whole cell. Calls with `k = 1` warm each side up for `min_batch_us`
/// first, and the fastest of them sizes that side's batch.
pub fn paired(
    rounds: usize,
    min_batch_us: f64,
    cpp: impl FnMut(u32) -> Option<f64>,
    rust: impl FnMut(u32) -> f64,
) -> Option<Paired> {
    paired_at_least(rounds, min_batch_us, 1, cpp, rust)
}

/// [`paired`] with no batch, warm-up call included, under `min_calls` calls:
/// for a harness whose own iteration count is a floor on its batches.
pub fn paired_at_least(
    rounds: usize,
    min_batch_us: f64,
    min_calls: u32,
    mut cpp: impl FnMut(u32) -> Option<f64>,
    mut rust: impl FnMut(u32) -> f64,
) -> Option<Paired> {
    assert!(rounds > 0, "at least one round");
    let floor = min_calls.max(1);
    let cpp_batch = batch_size(warm_up(min_batch_us, floor, &mut cpp)?, min_batch_us).max(floor);
    let rust_batch = batch_size(
        warm_up(min_batch_us, floor, |k| Some(rust(k)))?,
        min_batch_us,
    )
    .max(floor);
    let mut cpp_samples = Vec::with_capacity(rounds);
    let mut rust_samples = Vec::with_capacity(rounds);
    for round in 0..rounds {
        if round % 2 == 0 {
            cpp_samples.push(cpp(cpp_batch)?);
            rust_samples.push(rust(rust_batch));
        } else {
            rust_samples.push(rust(rust_batch));
            cpp_samples.push(cpp(cpp_batch)?);
        }
    }
    if std::env::var_os("BENCH_TRACE").is_some() {
        eprintln!("paired: batches of {cpp_batch} C++ and {rust_batch} Rust calls, us per call");
        eprintln!("  cpp  {cpp_samples:.1?}");
        eprintln!("  rust {rust_samples:.1?}");
    }
    let round_ratio = cpp_samples
        .iter()
        .zip(&rust_samples)
        .map(|(cpp, rust)| cpp / rust)
        .collect();
    Some(Paired {
        cpp: Spread::of(cpp_samples),
        rust: Spread::of(rust_samples),
        round_ratio: Spread::of(round_ratio),
    })
}

/// Runs `body` `k` times and returns the microseconds of one run, timing
/// only what `body` reports: each call returns the seconds of its own timed
/// region, so setup either side gets for free (a mesh clone, say) stays out.
pub fn per_run_us(k: u32, mut body: impl FnMut() -> f64) -> f64 {
    let total: f64 = (0..k).map(|_| body()).sum();
    total * 1e6 / f64::from(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn batches_reach_the_minimum_and_stay_bounded() {
        assert_eq!(batch_size(30.0, 2_000.0), 67);
        assert_eq!(batch_size(5_000.0, 2_000.0), 1);
        assert_eq!(batch_size(0.0, 2_000.0), 10_000);
        assert_eq!(batch_size(0.001, 2_000.0), 10_000);
    }

    #[test]
    fn quartiles_leave_one_slow_round_out() {
        let spread = Spread::of(vec![10.0, 10.2, 9.9, 10.1, 30.0, 10.0, 9.8, 10.3, 10.0]);
        assert_eq!(spread.median, 10.0);
        assert_eq!((spread.min, spread.max), (9.8, 30.0));
        // Sorted: 9.8 9.9 [10.0] 10.0 10.0 10.1 [10.2] 10.3 30.0.
        assert_eq!((spread.q1, spread.q3), (10.0, 10.2));
    }

    #[test]
    fn an_even_count_takes_the_mean_of_the_middle_pair() {
        let spread = Spread::of(vec![12.0, 9.0, 10.0, 11.0]);
        assert_eq!(spread.median, 10.5);
        assert_eq!((spread.q1, spread.q3), (9.0, 12.0));
    }

    #[test]
    fn warm_up_then_alternating_rounds() {
        let log = RefCell::new(Vec::new());
        let cpp_times = RefCell::new(vec![50.0, 10.0, 30.0, 20.0, 40.0].into_iter());
        let rust_times = RefCell::new(vec![5.0, 2.0, 3.0, 2.0, 4.0].into_iter());
        let result = paired(
            5,
            100.0,
            |k| {
                log.borrow_mut().push(('c', k));
                // Warm-up calls slow down, so the batch comes from the first.
                if k == 1 {
                    return Some(if log.borrow().len() == 1 { 40.0 } else { 70.0 });
                }
                cpp_times.borrow_mut().next()
            },
            |k| {
                log.borrow_mut().push(('r', k));
                if k == 1 {
                    return 30.0;
                }
                rust_times.borrow_mut().next().unwrap()
            },
        )
        .unwrap();
        // C++ warms up for 40 + 70 us, batches of 100 / 40 -> 3; Rust for
        // four calls of 30 us, batches of 100 / 30 -> 4. Then the order flips
        // every round.
        assert_eq!(
            *log.borrow(),
            [
                ('c', 1),
                ('c', 1),
                ('r', 1),
                ('r', 1),
                ('r', 1),
                ('r', 1),
                ('c', 3),
                ('r', 4),
                ('r', 4),
                ('c', 3),
                ('c', 3),
                ('r', 4),
                ('r', 4),
                ('c', 3),
                ('c', 3),
                ('r', 4),
            ]
        );
        assert_eq!(result.cpp.median, 30.0);
        assert_eq!(result.rust.median, 3.0);
        assert_eq!(result.ratio(), 10.0);
        // Rounds 10, 5, 10, 10, 10: the 5 is outside the quartiles.
        assert_eq!(result.round_ratio.min, 5.0);
        assert_eq!((result.round_ratio.q1, result.round_ratio.q3), (10.0, 10.0));
    }

    #[test]
    fn a_failed_cpp_call_fails_the_cell() {
        let mut calls = 0;
        let result = paired(
            3,
            100.0,
            |_| {
                calls += 1;
                (calls < 3).then_some(200.0)
            },
            |_| 1.0,
        );
        assert!(result.is_none());
        // Warm-up, round 0, and the failing call in round 1 -- nothing after.
        assert_eq!(calls, 3);
    }

    #[test]
    fn a_call_floor_applies_to_warm_up_and_batches() {
        let log = RefCell::new(Vec::new());
        let result = paired_at_least(
            2,
            2_000.0,
            20,
            |k| {
                log.borrow_mut().push(('c', k));
                Some(100.0)
            },
            |k| {
                log.borrow_mut().push(('r', k));
                1_000.0
            },
        )
        .unwrap();
        // One warm-up batch of 20 already spends 2,000 us of C++ (and
        // 20,000 of Rust); the computed batches (20 and 2) rise to the floor.
        assert_eq!(
            *log.borrow(),
            [
                ('c', 20),
                ('r', 20),
                ('c', 20),
                ('r', 20),
                ('r', 20),
                ('c', 20)
            ]
        );
        assert_eq!(result.ratio(), 0.1);
    }

    #[test]
    fn warm_up_caps_total_calls_not_batches() {
        let mut total_calls = 0u32;
        let fastest = warm_up(1_000.0, 20, |k| {
            total_calls += k;
            Some(0.0)
        });
        assert_eq!(fastest, Some(0.0));
        assert_eq!(total_calls, 10_000);
    }
}
