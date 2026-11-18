/** Timeline blocks: one period per line, `1600–1750 | Barroco | Bach, Vivaldi | descrição`. */
export interface Period {
  from: number;
  to: number;
  /** As written ("1600–1750", "1900–hoje"). */
  label: string;
  name: string;
  composers: string[];
  description: string;
}

export function parseTimeline(body: string, now = new Date().getFullYear()): Period[] {
  const out: Period[] = [];
  for (const line of body.split("\n")) {
    const cols = line.split("|").map((c) => c.trim());
    if (cols.length < 2) continue;
    const m = /^(-?\d+)\s*[–-]\s*(-?\d+|hoje)$/.exec(cols[0]!);
    if (!m) continue;
    out.push({
      from: Number(m[1]),
      to: m[2] === "hoje" ? now : Number(m[2]),
      label: cols[0]!.replace("-", "–"),
      name: cols[1]!,
      composers: (cols[2] ?? "")
        .split(",")
        .map((c) => c.trim())
        .filter(Boolean),
      description: cols[3] ?? "",
    });
  }
  return out.sort((a, b) => a.from - b.from);
}
