#!/usr/bin/env python3
"""Select which fuzz.yml matrix groups must run for a GitHub Actions event.

Safety model:
- Non-smoke events (`schedule`, `workflow_dispatch`, anything other than
  `push`/`pull_request`) always run all groups.
- Missing/zero/unreachable base commits, empty diffs, shared workspace/fuzz
  files, `draco-core`, or any unrecognized path always fall back to all groups.
- A crate `Cargo.toml` is treated as metadata-only ONLY when parsing both
  revisions with `tomllib` proves that `package.version` is the sole change.
- On `push` events, narrowing or skipping is allowed ONLY when the most recent
  non-metadata ancestor commit at or before `BASE_SHA` already has a completed,
  successful `fuzz.yml` run on the same branch. That prevents a follow-up
  release or single-crate push from cancelling an unfinished full campaign on
  the preceding commit.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

ALL_GROUPS: list[dict[str, Any]] = [
    {
        "group": "decode",
        "name": "draco decode",
        "targets": "decode_drc",
        "soak_seconds": 1800,
    },
    {
        "group": "encode",
        "name": "draco encode",
        "targets": "encode_drc",
        "soak_seconds": 3600,
        # Valence traversal starts at 1,000 faces (6 bytes/face), past
        # libFuzzer's 4,096 default; 16,384 covers the grammar's 2,048-face
        # ceiling and -len_control=0 lets mutations build on the grid seed.
        "extra_libfuzzer_args": "-max_len=16384 -len_control=0",
    },
    {
        "group": "mesh_text",
        "name": "OBJ/PLY/STL readers",
        "targets": "mesh_text_readers",
        # Dictionaries hand keyword-driven parsers whole tokens (measured
        # 2026-09-02: FBX +127/+215 edges, mesh_text +108/+5, KTX2 +10/+63).
        "dict": "mesh_text",
        "soak_seconds": 1800,
    },
    {
        "group": "mesh_text_round",
        "name": "OBJ/PLY/STL round trip",
        "targets": "mesh_text_roundtrip",
        # Writers keep the parser budget; caught a corrupt PLY header on its
        # very first replay of the readers' corpus.
        "dict": "mesh_text",
        "soak_seconds": 1800,
    },
    {
        "group": "fbx_read",
        "name": "FBX reader",
        "targets": "fbx_read_scene",
        "dict": "fbx",
        "soak_seconds": 1800,
    },
    {
        "group": "fbx_round",
        "name": "FBX round trip",
        "targets": "fbx_roundtrip",
        "dict": "fbx",
        "soak_seconds": 1800,
    },
    {
        "group": "gltf_compress",
        "name": "glTF compression",
        "targets": "compress_gltf",
        # Kept at one hour despite plateauing because each input is slow (~8
        # exec/s vs FBX's 3,000) and corpus replay alone took 1,547 s in the
        # 2026-10-01 soak. Half an hour would be almost all replay.
        "dict": "gltf",
        "soak_seconds": 3600,
    },
    {
        "group": "gltf_import",
        "name": "glTF import",
        "targets": "draco_gltf_import",
        "dict": "gltf",
        "soak_seconds": 1800,
    },
    {
        "group": "meshopt_decode",
        "name": "Meshopt buffer views",
        "targets": "meshopt_decode",
        "extra_libfuzzer_args": "-max_len=16388",
        "soak_seconds": 1800,
    },
    {
        "group": "ktx2",
        "name": "KTX2 transcode",
        "targets": "ktx2_transcode",
        # One hour because it was still climbing (7,846 -> 8,647 edges across
        # four soaks on 2026-09-24/-25) at ~400 exec/s.
        "dict": "ktx2",
        "soak_seconds": 3600,
    },
]

ALL_GROUP_IDS = {g["group"] for g in ALL_GROUPS}

CRATE_GROUPS: dict[str, set[str]] = {
    "draco-io": {"mesh_text", "mesh_text_round", "fbx_read", "fbx_round"},
    "draco-gltf": {"gltf_compress", "gltf_import", "meshopt_decode"},
    "draco-texture": {"ktx2"},
}

KNOWN_CRATES = {"draco-core", "draco-io", "draco-gltf", "draco-texture"}
ZERO_SHA = "0" * 40
MAX_METADATA_WALK = 20


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        text=True,
        capture_output=True,
        check=check,
    )


def commit_exists(sha: str) -> bool:
    if not sha or sha == ZERO_SHA:
        return False
    return git("cat-file", "-e", f"{sha}^{{commit}}", check=False).returncode == 0


def changed_paths(base_sha: str, head_sha: str) -> list[str]:
    out = git("diff", "--name-only", "--no-renames", f"{base_sha}..{head_sha}").stdout
    return [line.strip() for line in out.splitlines() if line.strip()]


def load_toml_at(rev: str, path: str) -> dict[str, Any] | None:
    proc = git("show", f"{rev}:{path}", check=False)
    if proc.returncode != 0:
        return None
    try:
        data = tomllib.loads(proc.stdout)
    except tomllib.TOMLDecodeError:
        return None
    return data if isinstance(data, dict) else None


def is_version_only_cargo_toml(path: str, base_sha: str, head_sha: str) -> bool:
    parts = Path(path).parts
    if len(parts) != 3 or parts[0] != "crates" or parts[2] != "Cargo.toml":
        return False
    if parts[1] not in KNOWN_CRATES:
        return False

    old = load_toml_at(base_sha, path)
    new = load_toml_at(head_sha, path)
    if old is None or new is None:
        return False

    old_pkg = old.get("package")
    new_pkg = new.get("package")
    if not isinstance(old_pkg, dict) or not isinstance(new_pkg, dict):
        return False
    if not isinstance(old_pkg.get("version"), str) or not isinstance(
        new_pkg.get("version"), str
    ):
        return False
    if not new_pkg["version"]:
        return False

    old_norm = {**old, "package": {**old_pkg, "version": "__VERSION__"}}
    new_norm = {**new, "package": {**new_pkg, "version": "__VERSION__"}}
    return old_norm == new_norm


def classify_path(path: str, base_sha: str, head_sha: str) -> set[str]:
    """Return the group IDs required for `path`. Empty set means metadata-only."""
    norm = path.replace("\\", "/")
    name = norm.rsplit("/", 1)[-1]

    if norm.endswith(".md") or name == "LICENSE" or norm == "web/Cargo.lock":
        return set()

    if is_version_only_cargo_toml(norm, base_sha, head_sha):
        return set()

    for crate, groups in CRATE_GROUPS.items():
        if norm.startswith(f"crates/{crate}/"):
            return set(groups)

    # `crates/draco-core/**`, workspace manifests/locks, `fuzz/**`, `testdata/**`,
    # workflow/planner changes, or anything unrecognized: run everything.
    return set(ALL_GROUP_IDS)


def select_groups_for_diff(
    paths: list[str], base_sha: str, head_sha: str
) -> tuple[set[str], str]:
    if not paths:
        return set(ALL_GROUP_IDS), "empty diff (fail-safe: all groups)"

    selected: set[str] = set()
    for path in paths:
        selected.update(classify_path(path, base_sha, head_sha))
        if selected == ALL_GROUP_IDS:
            return selected, f"path requires all groups: {path}"

    if not selected:
        return set(), f"metadata-only change ({len(paths)} file(s))"
    return selected, f"scoped change ({len(paths)} file(s)): {sorted(selected)}"


def has_successful_fuzz_run(sha: str, branch: str) -> bool:
    if not branch:
        return False
    proc = subprocess.run(
        [
            "gh",
            "run",
            "list",
            "--workflow",
            "fuzz.yml",
            "--branch",
            branch,
            "--commit",
            sha,
            "--json",
            "status,conclusion",
            "--limit",
            "20",
        ],
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        return False
    try:
        runs = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return False
    return any(
        r.get("status") == "completed" and r.get("conclusion") == "success"
        for r in runs
        if isinstance(r, dict)
    )


def ancestor_fuzz_is_green(base_sha: str, branch: str) -> tuple[bool, str]:
    """Verify the nearest non-metadata ancestor at or before `base_sha` passed Fuzz."""
    current = base_sha
    for _ in range(MAX_METADATA_WALK):
        if has_successful_fuzz_run(current, branch):
            return True, f"ancestor {current[:8]} has a successful Fuzz run"

        parents_proc = git("rev-list", "--parents", "-n", "1", current, check=False)
        if parents_proc.returncode != 0:
            return False, f"unable to inspect parents of {current[:8]}"
        parts = parents_proc.stdout.strip().split()
        if len(parts) != 2:
            return False, f"no green Fuzz run at {current[:8]} (root or merge commit)"
        parent = parts[1]
        paths = changed_paths(parent, current)
        groups, _ = select_groups_for_diff(paths, parent, current)
        if groups:
            return False, f"code commit {current[:8]} has no successful Fuzz run"
        current = parent

    return False, f"metadata walk exceeded {MAX_METADATA_WALK} commits"


def plan(
    event_name: str,
    base_sha: str,
    head_sha: str,
    branch: str,
) -> tuple[list[dict[str, Any]], str]:
    if event_name not in {"push", "pull_request"}:
        return ALL_GROUPS, f"non-smoke event ({event_name}): all groups"

    if not commit_exists(base_sha) or not commit_exists(head_sha):
        return ALL_GROUPS, "missing or unreachable base/head SHA (fail-safe: all groups)"

    paths = changed_paths(base_sha, head_sha)
    selected, reason = select_groups_for_diff(paths, base_sha, head_sha)

    if selected != ALL_GROUP_IDS and event_name == "push":
        ok, ancestor_reason = ancestor_fuzz_is_green(base_sha, branch)
        if not ok:
            return ALL_GROUPS, f"{reason}; fallback to all groups ({ancestor_reason})"
        reason = f"{reason}; {ancestor_reason}"

    matrix = [g for g in ALL_GROUPS if g["group"] in selected]
    return matrix, reason


def write_outputs(matrix: list[dict[str, Any]], reason: str) -> None:
    github_output = os.environ.get("GITHUB_OUTPUT")
    if github_output:
        with open(github_output, "a", encoding="utf-8") as fh:
            fh.write(f"matrix={json.dumps(matrix, separators=(',', ':'))}\n")
            fh.write(f"count={len(matrix)}\n")
            fh.write(f"reason={reason}\n")

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        names = ", ".join(g["name"] for g in matrix) if matrix else "none (skipped)"
        with open(summary_path, "a", encoding="utf-8") as fh:
            fh.write("### Fuzz plan\n\n")
            fh.write(f"- **Groups ({len(matrix)}/{len(ALL_GROUPS)}):** {names}\n")
            fh.write(f"- **Reason:** {reason}\n")

    print(f"count={len(matrix)} reason={reason}")
    if matrix:
        print("groups=" + ",".join(g["group"] for g in matrix))


def main() -> int:
    event_name = os.environ.get("EVENT_NAME", "")
    base_sha = os.environ.get("BASE_SHA", "")
    head_sha = os.environ.get("HEAD_SHA", "")
    branch = os.environ.get("BRANCH_NAME", "")
    matrix, reason = plan(event_name, base_sha, head_sha, branch)
    write_outputs(matrix, reason)
    return 0


if __name__ == "__main__":
    sys.exit(main())
