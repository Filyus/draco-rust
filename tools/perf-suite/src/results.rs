//! One run as one file, and many such files as one table.
//!
//! A run's directory holds logs and local paths and stays on the machine that
//! made it. What is worth keeping from other machines is its rows and what they
//! were taken on, so every run also writes a result file: JSON lines, the first
//! describing the run and the rest its rows. It names no path, so it can be
//! committed. `--compare <dir>` reads a directory of them.

use crate::json::{self, Fields, Json, Row};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// What a result file says about its run. Everything else in `meta.json` is a
/// path or repeats one.
const KEPT: [&str; 17] = [
    "label",
    "date",
    "time",
    "commit",
    "uncommitted",
    "cpu",
    "threads",
    "os",
    "os_version",
    "arch",
    "rustc",
    "cpp_version",
    "cpp_compiler",
    "cpp_flags",
    "pinned_cpu",
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
];

/// The parts of the comparison: a heading, the table its rows are in, and the
/// speeds it takes.
type Part = (&'static str, &'static str, fn(f64) -> bool);
const PARTS: [Part; 5] = [
    ("Synthetic, speeds 0-9", "seeded_sweep", |speed| {
        speed < 10.0
    }),
    ("Synthetic, speed 10", "seeded_sweep", |speed| speed == 10.0),
    ("Real models", "real_models", |_| true),
    ("Large sequential", "large_sequential", |_| true),
    ("Point clouds", "point_cloud_matrix", |_| true),
];

/// Whether `label` can stand in a file name on every system.
pub fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Compiler flags with every path taken out. A slash past the first character
/// is a path's; one at the start alone is how MSVC spells a flag.
fn without_paths(flags: &str) -> String {
    flags
        .split([' ', '\u{1f}'])
        .filter(|flag| !flag.is_empty())
        .map(|flag| {
            if flag.chars().skip(1).any(|c| matches!(c, '/' | '\\')) {
                "<path>"
            } else {
                flag
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Writes the result file of the run in `dir`, beside its report.
pub fn write(dir: &Path) -> Result<PathBuf, String> {
    let meta = json::read_rows(&dir.join("meta.json"))?
        .into_iter()
        .next()
        .ok_or_else(|| format!("{} holds no meta.json", dir.display()))?;
    let mut head = Row::new();
    head.insert("table".to_owned(), Json::Text("run".to_owned()));
    for key in KEPT {
        if meta.contains_key(key) {
            let value = meta.text(key);
            let value = if key.to_ascii_lowercase().ends_with("flags") {
                without_paths(&value)
            } else {
                value
            };
            head.insert(key.to_owned(), Json::Text(value));
        }
    }

    let mut failed = Vec::new();
    let mut body = String::new();
    let plan = meta.text("plan");
    let mut missing: Vec<&str> = plan.split(',').filter(|name| !name.is_empty()).collect();
    for step in json::read_rows(&dir.join("steps.jsonl"))? {
        let name = step.text("step");
        missing.retain(|planned| *planned != name);
        if step.text("status") == "failed" {
            // Its rows stop somewhere in the middle, so none are kept.
            failed.push(name);
            continue;
        }
        for mut row in json::read_rows(&dir.join(format!("{name}.jsonl")))? {
            row.insert("step".to_owned(), Json::Text(name.clone()));
            body.push_str(&json::line(&row));
            body.push('\n');
        }
    }
    head.insert("failed_steps".to_owned(), Json::Text(failed.join(",")));
    head.insert("missing_steps".to_owned(), Json::Text(missing.join(",")));

    let commit = meta.text("commit");
    let path = dir.join(format!(
        "{}-{}-{}-{}.result.jsonl",
        meta.text("date"),
        meta.text("time").replace(':', ""),
        &commit[..commit.len().min(8)],
        meta.text("label"),
    ));
    std::fs::write(&path, json::line(&head) + "\n" + &body)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

struct Taken {
    head: Row,
    rows: Vec<Row>,
}

/// The table over every result file in `dir`.
pub fn compare(dir: &Path) -> Result<String, String> {
    let entries = std::fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().ends_with(".result.jsonl"))
        .collect();
    paths.sort();
    let mut results = Vec::new();
    for path in &paths {
        let mut rows = json::read_rows(path)?.into_iter();
        let head = rows
            .next()
            .filter(|row| row.text("table") == "run")
            .ok_or_else(|| format!("{}: the first line describes no run", path.display()))?;
        results.push(Taken {
            head,
            rows: rows.collect(),
        });
    }
    if results.is_empty() {
        return Err(format!("no *.result.jsonl in {}", dir.display()));
    }
    Ok(render(&results))
}

/// The ratio of each of `operation`'s cells in one part of one result.
fn ratios(result: &Taken, part: &Part, operation: &str) -> Vec<f64> {
    let (_, table, takes) = part;
    result
        .rows
        .iter()
        .filter(|row| row.text("table") == *table && takes(row.number("speed")))
        .filter_map(|row| {
            // The sweep has a row per operation; the rest have both in one.
            let key = match row.text("operation").as_str() {
                "" => format!("{}_ratio_mid", &operation[..3]),
                own if own == operation => "ratio_mid".to_owned(),
                _ => return None,
            };
            Some(row.number(&key))
        })
        .filter(|ratio| ratio.is_finite())
        .collect()
}

/// Rows whose two sides wrote or decoded different things.
fn mismatches(result: &Taken) -> usize {
    result
        .rows
        .iter()
        .filter(|row| {
            row.flag("bytes_match") == Some(false)
                || row.flag("shapes_match") == Some(false)
                || (row.contains_key("cpp_bytes")
                    && row.number("cpp_bytes") != row.number("rust_bytes"))
        })
        .count()
}

/// The median over the runs, with their range when there is more than one.
fn cell(group: &[&Taken], part: &Part, operation: &str) -> String {
    let mut runs: Vec<f64> = group
        .iter()
        .map(|result| json::median(ratios(result, part, operation)))
        .filter(|ratio| ratio.is_finite())
        .collect();
    runs.sort_by(f64::total_cmp);
    match runs.as_slice() {
        [] => "n/a".to_owned(),
        [one] => format!("`{one:.2}x`"),
        [low, .., high] => format!("`{:.2}x [{low:.2}..{high:.2}]`", json::median(runs.clone())),
    }
}

fn render(results: &[Taken]) -> String {
    // A row is a machine and a C++ build. GitHub hands out different processors
    // under one label, so the processor is part of which machine it is.
    let mut groups: BTreeMap<[String; 6], Vec<&Taken>> = BTreeMap::new();
    let mut notes = String::new();
    for result in results {
        let head = &result.head;
        let when = format!(
            "{}, {}, {} {}",
            head.text("label"),
            head.text("cpu"),
            head.text("date"),
            head.text("time")
        );
        // Such a run measured no commit, so it has no row to be in.
        if head.text("uncommitted") != "0" {
            let _ = writeln!(
                notes,
                "- {when}: left out, the tree had uncommitted changes"
            );
            continue;
        }
        for (key, what) in [
            ("failed_steps", "failed steps"),
            ("missing_steps", "cut short before"),
        ] {
            let steps = head.text(key);
            if !steps.is_empty() {
                let _ = writeln!(notes, "- {when}: {what} {}", steps.replace(',', ", "));
            }
        }
        let key =
            ["os", "arch", "cpu", "cpp_compiler", "label", "cpp_flags"].map(|key| head.text(key));
        groups.entry(key).or_default().push(result);
    }

    let mut systems = String::from(
        "| system | C++ compiler | processor | C++ flags | Rust | commit | last run | runs | cells with different output |\n\
         | --- | --- | --- | --- | --- | --- | --- | ---: | ---: |\n",
    );
    let mut tables = [("encode", String::new()), ("decode", String::new())];
    for ([_, arch, cpu, compiler, label, flags], group) in &groups {
        // Only the runs that measured what the newest one did: the same code
        // on both sides, built by the same rustc on the same system.
        let newest = group
            .iter()
            .max_by_key(|result| (result.head.text("date"), result.head.text("time")))
            .expect("a group holds a run");
        let taken = |result: &Taken| {
            ["commit", "cpp_version", "rustc", "os_version"].map(|key| result.head.text(key))
        };
        let commit = newest.head.text("commit");
        let group: Vec<&Taken> = group
            .iter()
            .filter(|result| taken(result) == taken(newest))
            .copied()
            .collect();
        let _ = writeln!(
            systems,
            "| {label}: {} {arch} | {compiler} | {cpu} | `{flags}` | {} | `{}` | {} | {} | {} |",
            newest.head.text("os_version"),
            newest.head.text("rustc"),
            &commit[..commit.len().min(8)],
            newest.head.text("date"),
            group.len(),
            group
                .iter()
                .map(|result| mismatches(result))
                .max()
                .unwrap_or(0),
        );
        for (operation, table) in &mut tables {
            let _ = write!(table, "| {label} | {compiler} | {cpu} |");
            for part in &PARTS {
                let _ = write!(table, " {} |", cell(&group, part, operation));
            }
            table.push('\n');
        }
    }

    let mut out = String::from(
        "# draco-rust against C++ Draco, by system\n\n\
         C++ time over Rust time, so above `1x` Rust is faster. A figure is the \
         median over the cells of that part of one `tools/perf-suite` run; with \
         several runs it is their median, with the range across them. Each row \
         shows the runs of the newest commit measured there.\n\n\
         C++ Draco is its own ordinary CMake Release build, without link-time \
         optimization. Rust is this repository's release profile, which has it \
         (`lto = \"fat\"`, one codegen unit).\n\n\
         Read the ratios and not the times: GitHub's machines are shared, and two \
         runs may land on different processors.\n",
    );
    for (operation, table) in &tables {
        let _ = write!(
            out,
            "\n## {}{}\n\n| system | C++ compiler | processor |",
            operation[..1].to_ascii_uppercase(),
            &operation[1..]
        );
        for (heading, ..) in &PARTS {
            let _ = write!(out, " {heading} |");
        }
        let _ = writeln!(
            out,
            "\n| --- | --- | --- |{}",
            " ---: |".repeat(PARTS.len())
        );
        out.push_str(table);
    }
    let _ = write!(out, "\n## Systems\n\n{systems}");
    if !notes.is_empty() {
        let _ = write!(out, "\n## Notes\n\n{notes}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_leave_the_flags_and_msvc_spellings_stay() {
        assert_eq!(
            without_paths("/DWIN32 /EHsc /O2 -march=x86-64 -Ilocal/x local/y"),
            "/DWIN32 /EHsc /O2 -march=x86-64 <path> <path>"
        );
    }

    #[test]
    fn labels_are_file_names() {
        assert!(valid_label("windows-11-arm_msvc.2"));
        assert!(!valid_label("a/b") && !valid_label("") && !valid_label("my laptop"));
    }

    /// Two runs of one machine and one of another, written and compared.
    #[test]
    fn runs_become_one_table() {
        let root = std::env::temp_dir().join(format!("perf-suite-results-{}", std::process::id()));
        let kept = root.join("kept");
        std::fs::create_dir_all(&kept).unwrap();
        for (index, (cpu, encode, commit, flags, uncommitted)) in [
            ("CPU A", 2.0, "aaaaaaaaaa", "-O3", "0"),
            ("CPU A", 3.0, "aaaaaaaaaa", "-O3", "0"),
            ("CPU B", 1.5, "aaaaaaaaaa", "-O3", "0"),
            ("CPU B", 1.25, "bbbbbbbbbb", "-O3", "0"),
            // Another C++ build is another row, and a dirty tree is none.
            ("CPU A", 7.0, "aaaaaaaaaa", "-O3 -march=native", "0"),
            ("CPU A", 9.0, "aaaaaaaaaa", "-O3", "2"),
        ]
        .into_iter()
        .enumerate()
        {
            let dir = root.join(index.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            let meta = json::object(&[
                ("label", "box".to_owned()),
                ("date", "2026-12-27".to_owned()),
                ("time", format!("10:00:0{index}")),
                ("commit", commit.to_owned()),
                ("uncommitted", uncommitted.to_owned()),
                ("cpu", cpu.to_owned()),
                ("cpp_flags", flags.to_owned()),
                ("plan", "sweep,clouds,models".to_owned()),
                ("cpp_library", "somewhere-local".to_owned()),
            ]);
            std::fs::write(dir.join("meta.json"), meta).unwrap();
            std::fs::write(
                dir.join("steps.jsonl"),
                "{\"step\":\"sweep\",\"status\":\"ok\"}\n{\"step\":\"clouds\",\"status\":\"failed\"}\n",
            )
            .unwrap();
            std::fs::write(
                dir.join("sweep.jsonl"),
                format!(
                    "{{\"table\":\"seeded_sweep\",\"operation\":\"encode\",\"speed\":10,\"ratio_mid\":{encode},\"bytes_match\":false}}\n\
                     {{\"table\":\"real_models\",\"speed\":0,\"enc_ratio_mid\":4,\"dec_ratio_mid\":5}}\n"
                ),
            )
            .unwrap();
            let path = write(&dir).unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(!text.contains("somewhere-local"), "{text}");
            std::fs::copy(&path, kept.join(path.file_name().unwrap())).unwrap();
        }
        let table = compare(&kept).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(
            table.contains("| CPU A | n/a | `2.50x [2.00..3.00]` | `4.00x [4.00..4.00]` |"),
            "{table}"
        );
        assert!(
            table.contains("| CPU B | n/a | `1.25x` | `4.00x` |"),
            "{table}"
        );
        assert!(table.contains("| CPU B | n/a | n/a | `5.00x` |"), "{table}");
        assert!(table.contains("| CPU A | n/a | `7.00x` |"), "{table}");
        assert!(!table.contains("9.00"), "{table}");
        assert!(table.contains("left out, the tree had"), "{table}");
        assert!(table.contains("failed steps clouds"), "{table}");
        assert!(table.contains("cut short before models"), "{table}");
    }
}
