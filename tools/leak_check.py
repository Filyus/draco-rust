#!/usr/bin/env python3
"""Refuse commits that carry machine-local details into the history.

A path on the author's disk, a home directory, a note-store reference or an
address means nothing to anyone else and stays readable in the history long
after the line is fixed. This looks for them in what a commit adds and in its
message -- every commit of a range, since a line added in one commit and
removed in the next is still in the history.

    tools/leak_check.py <rev-range>     each commit of a range, e.g. origin/main..HEAD
    tools/leak_check.py --staged        what `git commit` would record now
    tools/leak_check.py --pre-push      a git pre-push hook: the ranges on stdin
    tools/leak_check.py --hook          a Claude Code PreToolUse hook (JSON on stdin)

A line that has to keep a match says so with `leak-check: allow` on it.
Exit 0 when clean, 1 with a list when not; `--hook` exits 2, which is how a
PreToolUse hook refuses the call.
"""

import json
import os
import re
import subprocess
import sys

ALLOW = 'leak-check: allow'

PATTERNS = [
    ('absolute drive path', re.compile(r'(?<![A-Za-z0-9])[A-Za-z]:[\\/]{1,2}[A-Za-z0-9_.$ -]+[\\/]')),
    ('Git Bash drive path', re.compile(r'(?<![\w.])/[a-z]/(?:Users|Projects|home)/')),
    ('home directory', re.compile(r'(?<![\w.])/(?:home|Users)/[A-Za-z0-9_.-]+/')),
    ('Windows profile folder', re.compile(r'\bApp' r'Data\b')),
    ('note-store reference', re.compile(r'\bKB[ -]?#?\d+\b|\bkb:(?:task|observation|decision|invariant|reading)/')),
    ('email address', re.compile(r'[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b')),
]

# Addresses that name no one.
EMAIL_OK = re.compile(r'@(?:[\w.-]*\.)?(?:example\.(?:com|org|net)|github\.com)\b|noreply', re.I)

ZERO = '0' * 40


def git(*args):
    return subprocess.run(['git', *args], check=True, capture_output=True).stdout.decode(
        'utf-8', 'replace')


def findings(text, where):
    found = []
    for number, line in enumerate(text.split('\n'), 1):
        if ALLOW in line:
            continue
        for name, pattern in PATTERNS:
            for match in pattern.finditer(line):
                if name == 'email address' and EMAIL_OK.search(match.group(0)):
                    continue
                found.append(f'{where(number)}: {name}: {line.strip()[:160]}')
                break
    return found


def added_lines(diff):
    """The `+` lines of a unified diff, each with the file and line it lands on."""
    out, path, line = [], None, 0
    for raw in diff.split('\n'):
        if raw.startswith('+++ '):
            path = raw[6:] if raw.startswith('+++ b/') else None
        elif raw.startswith('@@'):
            hunk = re.search(r'\+(\d+)', raw)
            line = int(hunk.group(1)) if hunk else 0
        elif path and raw.startswith('+'):
            out.append((path, line, raw[1:]))
            line += 1
        elif path and not raw.startswith('-'):
            line += 1
    return out


def check_diff(diff, label):
    found = []
    for path, line, text in added_lines(diff):
        found += findings(text, lambda _, p=path, n=line: f'{label}{p}:{n}')
    return found


def check_commit(commit):
    short = commit[:8]
    found = findings(git('log', '-1', '--format=%B', commit),
                     lambda n: f'{short} message line {n}')
    # The first parent's diff; a root commit against the empty tree.
    diff = git('show', '--format=', '--no-color', '--unified=0', '--no-ext-diff',
               '--first-parent', commit)
    return found + check_diff(diff, f'{short} ')


def check_range(spec):
    found = []
    for commit in git('rev-list', '--no-merges', *spec).split():
        found += check_commit(commit)
    return found


def check_staged():
    return check_diff(git('diff', '--cached', '--no-color', '--unified=0', '--no-ext-diff'),
                      'staged ')


def push_base():
    """What a push is measured from: the upstream, else every remote branch."""
    upstream = subprocess.run(['git', 'rev-parse', '--verify', '-q', '@{upstream}'],
                              capture_output=True).stdout.decode().strip()
    return [f'{upstream}..HEAD'] if upstream else ['HEAD', '--not', '--remotes']


def commit_message(command, cwd):
    """The message a `git commit` command line carries, as far as it can be read.

    Only the message: the rest of the line (a `cd` into a checkout, a path
    passed to another tool) never reaches the history."""
    parts = []
    # -m / --message, quoted or bare, as many as are given.
    for match in re.finditer(
            r'(?:^|\s)(?:-m|--message)(?:=|\s+)("(?:[^"\\]|\\.)*"|\'[^\']*\'|\S+)', command):
        value = match.group(1)
        parts.append(value[1:-1] if value[:1] in '"\'' else value)
    # Heredoc bodies, which is how `-F -` is fed.
    for match in re.finditer(r'<<-?\s*([\'"]?)(\w+)\1[^\n]*\n(.*?)\n\s*\2\s*(?:\n|$)',
                             command, re.S):
        parts.append(match.group(3))
    # -F / --file naming a file, read relative to where the command runs.
    for match in re.finditer(r'(?:^|\s)(?:-F|--file)(?:=|\s+)("[^"]*"|\'[^\']*\'|\S+)', command):
        path = match.group(1).strip('"\'')
        if path != '-':
            try:
                with open(os.path.join(cwd, path), encoding='utf-8', errors='replace') as f:
                    parts.append(f.read())
            except OSError:
                pass
    return '\n'.join(parts)


def hook():
    payload = json.load(sys.stdin)
    command = (payload.get('tool_input') or {}).get('command') or ''
    found = []
    if re.search(r'\bgit\b[^\n|;&]*\bcommit\b', command):
        message = commit_message(command, payload.get('cwd') or os.getcwd())
        found += findings(message, lambda n: f'commit message line {n}')
        found += check_staged()
    if re.search(r'\bgit\b[^\n|;&]*\bpush\b', command):
        found += check_range(push_base())
    if found:
        print('leak_check: machine-local details would enter the history:', file=sys.stderr)
        for line in found:
            print('  ' + line, file=sys.stderr)
        print(f'Remove them, or mark a line that must keep one with "{ALLOW}".',
              file=sys.stderr)
        return 2
    return 0


def pre_push():
    found = []
    for line in sys.stdin.read().split('\n'):
        parts = line.split()
        if len(parts) != 4 or parts[1] == ZERO:
            continue  # malformed, or a deletion
        local, remote = parts[1], parts[3]
        spec = [local, '--not', '--remotes'] if remote == ZERO else [f'{remote}..{local}']
        found += check_range(spec)
    return found


def main(args):
    if args == ['--hook']:
        return hook()
    if args == ['--staged']:
        found = check_staged()
    elif args == ['--pre-push']:
        found = pre_push()
    elif len(args) == 1 and not args[0].startswith('-'):
        found = check_range([args[0]])
    else:
        print(__doc__, file=sys.stderr)
        return 2
    for line in found:
        print(line)
    if found:
        print(f'{len(found)} finding(s); remove them, or mark a line that must keep one '
              f'with "{ALLOW}".', file=sys.stderr)
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
