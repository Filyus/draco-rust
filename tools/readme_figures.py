#!/usr/bin/env python3
"""Build the README header, speed charts and speed text from PERFORMANCE.md.

Every figure comes from a table in PERFORMANCE.md, so a new measurement needs
one run of this script and no drawing. The versions come from the
`readme-figures` comment there, because the measured version is a property of
the measurement and not of what Cargo.toml says today.

    tools/readme_figures.py            rewrite the pictures and the README blocks
    tools/readme_figures.py --check    exit 1 if any of them is out of date

It writes `.github/assets/readme-header.svg`, `speed-light.svg`,
`speed-dark.svg`, and the two blocks of README.md between `readme-figures`
comments. `.github/assets/dragon.webp` is the fixed picture behind the header.
A table that is missing or has a different shape is an error, never a guess.
"""

import base64
import re
import statistics
import sys
import textwrap
from decimal import ROUND_DOWN, ROUND_HALF_DOWN, Decimal
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

ROOT = Path(__file__).resolve().parent.parent
ASSETS = Path('.github/assets')
SETUP = 'Single thread, Ryzen AI 7 350, Windows x64'
FONT = "Inter,'Segoe UI',Helvetica,Arial,sans-serif"

LIGHT = dict(card='#f6f8fa', ink='#1f2328', muted='#59636e', grid='#d1d9e0',
             axis='#59636e', encode='#d9591c', decode='#2a78d6')
DARK = dict(card='#0b1326', ink='#eef3ff', muted='#a9b8d8', grid='#1f2c4a',
            axis='#7f93bd', encode='#e0672a', decode='#3f8ae8')


def fail(message):
    sys.exit(f'readme_figures: {message}')


# Reading PERFORMANCE.md

def section(text, title):
    """The body under the one `###` heading that starts with `title`."""
    found = [part for part in re.split(r'^#{2,3} ', text, flags=re.M)[1:]
             if part.startswith(title)]
    if len(found) != 1:
        fail(f'PERFORMANCE.md has {len(found)} sections starting with "{title}", expected 1')
    return found[0]


def tables(body):
    """Each table as a list of rows, each row a list of cells, header first."""
    found, rows = [], []
    for line in body.split('\n') + ['']:
        if line.startswith('|'):
            rows.append([cell.strip().strip('`') for cell in line.strip().strip('|').split('|')])
        elif rows:
            found.append([rows[0]] + rows[2:])
            rows = []
    return found


def table(body, *columns):
    """The one table whose header has all of `columns`."""
    found = [t for t in tables(body) if all(c in t[0] for c in columns)]
    if len(found) != 1:
        fail(f'{len(found)} tables with the columns {columns} under '
             f'"{body.splitlines()[0]}", expected 1')
    return found[0]


def ratios(cell):
    """`1.61x [1.59..1.63]` is one ratio, `1.47-2.03x` is two."""
    match = re.match(r'(\d+\.\d+)(?:-(\d+\.\d+))?x', cell)
    if not match:
        fail(f'"{cell}" is not a ratio')
    return [Decimal(g) for g in match.groups() if g]


def column(rows, *indexes):
    values = [v for row in rows for i in indexes for v in ratios(row[i])]
    if not values:
        fail('a table has no rows')
    return values


def span(values):
    return min(values), max(values)


def read_figures(text):
    label = re.search(r'<!-- readme-figures: draco-core (\S+) vs C\+\+ Draco (\S+), (\S+) -->', text)
    if not label:
        fail('PERFORMANCE.md has no readme-figures comment naming the versions')

    # Two tables of the same shape: encode, then decode.
    models = [t for t in tables(section(text, 'Real Models, Compress')) if '@0' in t[0]]
    if len(models) != 2:
        fail(f'Real Models has {len(models)} speed tables, expected 2')
    slow, fast = [], []
    for rows in models:
        speeds = [rows[0].index(f'@{speed}') for speed in range(11)]
        slow.append(column(rows[1:], *speeds[:10]))
        fast.append(column(rows[1:], speeds[10]))

    # The cells are medians. The lower ends are the worst single run, which the
    # text around the table names; there can be several, so take the lowest.
    body = section(text, 'Small Meshes')
    # Encode is read at the usual 8 and 11 bits; at 14 and 16 the lead is larger.
    # Decode has one column, for all the bits.
    small = table(body, 'encode, 8 bits', 'encode, 11 bits', 'decode, all bits')
    single = {'encode': [], 'decode': []}
    for ratio, kind in re.findall(r'`(\d+\.\d+)x`\s+on\s+(encode|decode)', body):
        single[kind].append(Decimal(ratio))
    if not all(single.values()):
        fail('Small Meshes no longer names the lowest ratio of any run')
    small_encode = column(small[1:], small[0].index('encode, 8 bits'),
                          small[0].index('encode, 11 bits')) + single['encode']
    small_decode = column(small[1:], small[0].index('decode, all bits')) + single['decode']

    sweep = table(section(text, 'Synthetic meshes'), 'Speed', 'Encode', 'Decode')
    clouds = table(section(text, 'Point Clouds, Both'), 'coder', 'C++ encode', 'C++ decode')
    large = table(section(text, 'Large Sequential'), 'mesh', 'C++ encode', 'C++ decode')

    def after(rows, name):
        """The ratio column, which has no title, stands after the Rust one."""
        index = rows[0].index(name) + 1
        if rows[0][index]:
            fail(f'expected an untitled ratio column after "{name}"')
        return column(rows[1:], index)

    def named(rows, name):
        return column(rows[1:], rows[0].index(name))

    compilers = section(text, 'What The C++ Compiler Changes')
    by_compiler = table(compilers, 'speed 10', 'laptop, MSVC')
    gcc = [i for i, name in enumerate(by_compiler[0]) if name.startswith('laptop, gcc')]
    gcc_large = [row for row in by_compiler if row[0] == 'large sequential, encode']
    gcc_sweep = re.search(r'`(\d+\.\d+-\d+\.\d+x)`\s+and\s+`(\d+\.\d+-\d+\.\d+x)`\s+with\s+gcc',
                          compilers)
    if len(gcc) != 1 or len(gcc_large) != 1 or not gcc_sweep:
        fail('the compiler section no longer gives the gcc ratios')

    return dict(
        core=label[1], cpp=label[2], compiler=label[3],
        rows=[
            ('Real models, speeds 0–9', ', '.join(dict.fromkeys(
                row[0].split(' (')[0].split()[-1] for row in models[0][1:])),
             span(slow[0]), span(slow[1])),
            ('Real models, speed 10', 'fastest setting', span(fast[0]), span(fast[1])),
            ('Small meshes', f'{small[1][0]} to {small[-1][0]} faces, encode at 8 and 11 bits',
             span(small_encode), span(small_decode)),
            ('Synthetic meshes', '12 meshes, median per speed',
             span(named(sweep, 'Encode')), span(named(sweep, 'Decode'))),
            ('Point clouds', '20k and 200k points',
             span(after(clouds, 'Rust encode')), span(after(clouds, 'Rust decode'))),
            ('Large sequential meshes', '131k to 2.9M faces, speed 10',
             span(after(large, 'Rust encode')), span(after(large, 'Rust decode'))),
        ],
        typical=(statistics.median(slow[0]), statistics.median(slow[1])),
        gcc_sweep=(ratios(gcc_sweep[1]), ratios(gcc_sweep[2])),
        gcc_large=ratios(gcc_large[0][gcc[0]]),
    )


# Writing

def show(value):
    """One decimal, cut and never rounded up: 1.16 is shown as 1.1."""
    return str(value.quantize(Decimal('0.1'), ROUND_DOWN))


def dash(pair):
    return f'{show(pair[0])}–{show(pair[1])}'


def exact(pair):
    return f'{pair[0]}–{pair[1]}'


def words(pair):
    return f'{show(pair[0])} to {show(pair[1])}'


def overall(figures):
    pairs = [pair for row in figures['rows'] for pair in row[2:]]
    return min(p[0] for p in pairs), max(p[1] for p in pairs)


def chart(figures, colors):
    left, unit, top, step = 270, 122, 102, 58
    rows = figures['rows']
    bottom = top + step * len(rows) + 12
    height = bottom + 36
    last = int(overall(figures)[1]) + 1
    # Four whole units fit at full scale; a longer lead narrows the unit.
    unit = min(unit, 488 / (last - 1))

    def x(ratio):
        return left + unit * (float(ratio) - 1)

    def text(px, py, size, color, content, extra=''):
        return (f'<text x="{px:g}" y="{py:g}" font-size="{size}" fill="{colors[color]}"{extra}>'
                f'{escape(content)}</text>')

    title = f'draco-core {figures["core"]} vs C++ Draco {figures["cpp"]}'
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 850 {height}" width="850" '
        f'height="{height}" role="img" aria-label={quoteattr("Relative speed, " + title)} '
        f'font-family="{FONT}">',
        f'<rect width="850" height="{height}" rx="8" fill="{colors["card"]}"/>',
        text(28, 38, 19, 'ink', title, ' font-weight="700"'),
        text(28, 60, 13, 'muted', 'Relative speed, lowest to highest in each benchmark. '
             'Further right is faster.'),
        text(28, 78, 13, 'muted', f'{SETUP}. C++ built with {figures["compiler"]}.'),
    ]
    for px, kind in ((640, 'encode'), (736, 'decode')):
        out.append(f'<rect x="{px}" y="26" width="18" height="10" rx="4" fill="{colors[kind]}"/>')
        out.append(text(px + 24, 36, 13, 'ink', kind.capitalize()))
    for tick in range(1, last + 1):
        color, width = ('axis', 1.5) if tick == 1 else ('grid', 1)
        out.append(f'<line x1="{x(tick):g}" x2="{x(tick):g}" y1="{top}" y2="{bottom}" '
                   f'stroke="{colors[color]}" stroke-width="{width}"/>')
        out.append(text(x(tick), bottom + 18, 12, 'muted', 'C++ = 1×' if tick == 1 else f'{tick}×',
                        ' text-anchor="middle"'))
    for index, (name, note, encode, decode) in enumerate(rows):
        y = top + 16 + step * index
        out.append(text(28, y + 12, 14, 'ink', name, ' font-weight="600"'))
        out.append(text(28, y + 30, 12, 'muted', note))
        for bar, kind, (lowest, highest) in ((y, 'encode', encode), (y + 17, 'decode', decode)):
            out.append(f'<rect x="{x(lowest):.1f}" y="{bar}" width="{x(highest) - x(lowest):.1f}" '
                       f'height="13" rx="4" fill="{colors[kind]}"/>')
            out.append(text(round(x(highest) + 8, 1), bar + 11, 12, 'ink',
                            dash((lowest, highest)) + '×'))
    return '\n'.join(out + ['</svg>', ''])


def header(figures, dragon):
    picture = base64.b64encode(dragon).decode('ascii')
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 480" width="1280" height="480" role="img" aria-label="draco-rust" font-family="{FONT}">
<clipPath id="card"><rect width="1280" height="480" rx="16"/></clipPath>
<image width="1280" height="480" clip-path="url(#card)" href="data:image/webp;base64,{picture}"/>
<text x="62" y="143" font-size="78" font-weight="700" letter-spacing="-3" fill="#eef3ff">draco<tspan fill="#ff8a3d">-rust</tspan></text>
<text x="64" y="205" font-size="27" fill="#a9b8d8">3D geometry compression</text>
<text x="64" y="244" font-size="27" fill="#a9b8d8">in pure Rust</text>
<text x="64" y="319" font-size="37" font-weight="700" letter-spacing="-1" fill="#ff8a3d">{dash(overall(figures))}×</text>
<text x="64" y="348" font-size="21" fill="#a9b8d8">encode and decode speed</text>
<text x="64" y="380" font-size="18" fill="#93a6cf">draco-core {escape(figures["core"])} vs C++ Draco {escape(figures["cpp"])}</text>
</svg>
'''


def header_block(figures):
    alt = (f'draco-rust: 3D geometry compression in pure Rust. draco-core {figures["core"]} encodes '
           f'and decodes at {words(overall(figures))} times the speed of C++ Draco '
           f'{figures["cpp"]} built with {figures["compiler"]}.')
    return (f'<p align="center">\n  <img src="{ASSETS.as_posix()}/readme-header.svg" width="100%" '
            f'alt={quoteattr(alt)}>\n</p>')


def speed_block(figures):
    alt = (f'Speed of draco-core {figures["core"]} relative to C++ Draco {figures["cpp"]} built '
           f'with {figures["compiler"]}, encode and decode. {SETUP}. ')
    alt += ' '.join(f'{name.replace("–", " to ")}: {words(encode)} and {words(decode)} times.'
                    for name, _, encode, decode in figures['rows'])
    encode, decode = (value.quantize(Decimal('0.1'), ROUND_HALF_DOWN)
                      for value in figures['typical'])
    prose = (
        'Faster than C++ Draco on real models, point clouds and both small and synthetic meshes. '
        'The gain depends on the mesh and the speed setting: a real model at speeds 0–9 typically '
        f'encodes about {encode}x and decodes about {decode}x as fast. '
        'Against a gcc build the lead is smaller: synthetic meshes encode '
        f'{exact(figures["gcc_sweep"][0])}x and decode {exact(figures["gcc_sweep"][1])}x as fast at '
        f'speeds 0–9; large sequential meshes encode {exact(figures["gcc_large"])}x as fast.')
    # The first sentence is a claim about every row, so it has to hold.
    if overall(figures)[0] <= 1 or min(figures['gcc_sweep'][1]) <= 1:
        fail('a case is not faster than C++ Draco, so the README text no longer holds')
    assets = ASSETS.as_posix()
    return '\n'.join([
        '<picture>',
        f'  <source media="(prefers-color-scheme: dark)" srcset="{assets}/speed-dark.svg">',
        f'  <img src="{assets}/speed-light.svg" width="100%" alt={quoteattr(alt)}>',
        '</picture>',
        '',
        textwrap.fill(prose, 79, break_on_hyphens=False),
    ])


def replace_block(readme, name, content):
    pattern = re.compile(rf'(<!-- readme-figures: {name} -->\n).*?(\n<!-- /readme-figures -->)', re.S)
    readme, count = pattern.subn(lambda m: m[1] + content + m[2], readme)
    if count != 1:
        fail(f'README.md has {count} "{name}" blocks, expected 1')
    return readme


def main():
    if sys.argv[1:] not in ([], ['--check']):
        sys.exit(__doc__)
    figures = read_figures((ROOT / 'PERFORMANCE.md').read_text(encoding='utf-8'))
    readme = (ROOT / 'README.md').read_text(encoding='utf-8')
    readme = replace_block(readme, 'header', header_block(figures))
    readme = replace_block(readme, 'speed', speed_block(figures))
    outputs = {
        ASSETS / 'readme-header.svg': header(figures, (ROOT / ASSETS / 'dragon.webp').read_bytes()),
        ASSETS / 'speed-light.svg': chart(figures, LIGHT),
        ASSETS / 'speed-dark.svg': chart(figures, DARK),
        Path('README.md'): readme,
    }
    stale = [path for path, content in outputs.items()
             if not (ROOT / path).exists() or (ROOT / path).read_text(encoding='utf-8') != content]
    if sys.argv[1:]:
        if stale:
            fail(f'out of date: {", ".join(p.as_posix() for p in stale)}; '
                 'run python3 tools/readme_figures.py')
        return
    for path in stale:
        (ROOT / path).write_text(outputs[path], encoding='utf-8', newline='\n')
        print(f'wrote {path.as_posix()}')


if __name__ == '__main__':
    main()
