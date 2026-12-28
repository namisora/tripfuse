#!/usr/bin/env python3
"""chart.py: draws docs/images/bench-*.svg from the first table in docs/benchmarks.md."""
import re
from pathlib import Path

docs = Path(__file__).resolve().parent.parent / "docs"
table = (docs / "benchmarks.md").read_text().split("|---|", 1)[1].split("\n\n", 1)[0]
rows = []
for line in table.splitlines()[1:]:
    c = [x.strip() for x in line.strip("|").split("|")]
    if "/s" in c[1]:
        rows.append((c[0], *(int(re.match(r"[\d,]+", x)[0].replace(",", "")) for x in c[2:4])))

LEFT, WIDTH, BAR, GROUP, TOP, FULL = 150, 760, 12, 44, 76, 520
top = max(r[1] for r in rows)
for mode, ink, soft, a, b in (("light", "#191919", "#666666", "#257de0", "#f47230"), ("dark", "#efefef", "#9c9c9c", "#338ced", "#e76624")):
    out = [f'<text x="0" y="18" fill="{ink}" font-size="15" font-weight="600">Requests per second with OWASP CRS, one nginx worker</text>']
    for x, color, name in ((LEFT, a, "tripfuse"), (LEFT + 90, b, "ModSecurity 3.0.19")):
        out.append(f'<rect x="{x}" y="38" width="12" height="12" rx="3" fill="{color}"/><text x="{x + 18}" y="48" fill="{soft}">{name}</text>')
    for i, (name, ours, theirs) in enumerate(rows):
        y = TOP + i * GROUP
        out.append(f'<text x="{LEFT - 12}" y="{y + 17}" text-anchor="end" fill="{ink}">{name}</text>')
        for j, (v, color) in enumerate(((ours, a), (theirs, b))):
            w, yy = max(2, v / top * FULL), y + j * (BAR + 2)
            r = min(4, w / 2)
            out.append(f'<path d="M{LEFT} {yy}h{w - r:.1f}a{r:.1f} {r:.1f} 0 0 1 {r:.1f} {r:.1f}v{BAR - 2 * r:.1f}a{r:.1f} {r:.1f} 0 0 1 -{r:.1f} {r:.1f}h-{w - r:.1f}z" fill="{color}"/>'
                       f'<text x="{LEFT + w + 8:.1f}" y="{yy + 10}" fill="{soft}" font-size="12">{v:,}</text>')
    h = TOP + len(rows) * GROUP
    out.append(f'<path d="M{LEFT} {TOP - 6}V{h - 10}" stroke="{soft}" stroke-opacity=".5"/>')
    (docs / f"images/bench-{mode}.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {h}" width="{WIDTH}" height="{h}" font-size="13" '
        f'font-family="-apple-system,Segoe UI,Helvetica,Arial,sans-serif">' + "\n".join(out) + "</svg>\n")
