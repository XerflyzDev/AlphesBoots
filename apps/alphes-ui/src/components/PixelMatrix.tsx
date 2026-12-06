/**
 * Architectural SVG pixel-dither / dot-matrix pattern bands and crisp vector
 * pixel numerals inspired by the Carbon Black / Graphite Navy / Electric Cyan aesthetic.
 * Strictly geometric edge decoration — never placed behind body copy.
 */

interface HeroMatrixBandProps {
  active: boolean;
}

export function HeroMatrixBand({ active }: HeroMatrixBandProps) {
  const cols = 42;
  const rows = 5;
  const cell = 6;
  const gap = 2;
  const step = cell + gap;
  const width = cols * step - gap;
  const height = rows * step - gap;

  const rects: { x: number; y: number; w: number; h: number; fill: string; opacity: number }[] = [];

  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x = c * step;
      const y = r * step;

      // Zone 1 (left 0..11): Vertical signal bars
      if (c < 12) {
        if (c % 2 === 0 || (active && r >= 2)) {
          const isCyan = active ? (c + r) % 3 !== 0 : c >= 8 && r >= 2;
          rects.push({
            x,
            y,
            w: 3,
            h: cell,
            fill: isCyan ? "#50EBFF" : "#1C2633",
            opacity: isCyan ? (active ? 0.92 : 0.48) : 0.9,
          });
        }
        continue;
      }

      // Zone 2 (middle 12..28): Crisp diagonal checkerboard dither
      if (c < 29) {
        const diag = (c - 12) + r * 2;
        if ((c + r) % 2 === 0) {
          const isWhite = diag > 12 && diag < 22;
          const isCyan = diag >= 22;
          rects.push({
            x,
            y,
            w: cell,
            h: cell,
            fill: isCyan ? "#50EBFF" : isWhite ? "#F5F5F5" : "#1C2633",
            opacity: isCyan ? (active ? 0.95 : 0.55) : isWhite ? (active ? 0.85 : 0.42) : 0.95,
          });
        }
        continue;
      }

      // Zone 3 (right 29..41): Precision dot-matrix field on Graphite Navy
      const isDotLit = (c + r * 3) % 3 === 0;
      rects.push({
        x: x + 1.5,
        y: y + 1.5,
        w: 3,
        h: 3,
        fill: isDotLit ? (active ? "#50EBFF" : "#F5F5F5") : "#283647",
        opacity: isDotLit ? (active ? 0.95 : 0.52) : 0.75,
      });
    }
  }

  return (
    <div
      aria-hidden="true"
      className="relative overflow-hidden border-t border-[#1C2633] bg-[#0F1319] px-4 py-2"
    >
      <div className="flex items-center justify-between gap-4">
        <svg
          width={width}
          height={height}
          viewBox={`0 0 ${width} ${height}`}
          fill="none"
          className="h-[30px] w-auto max-w-full shrink-0"
        >
          {rects.map((rect, idx) => (
            <rect
              key={idx}
              x={rect.x}
              y={rect.y}
              width={rect.w}
              height={rect.h}
              fill={rect.fill}
              fillOpacity={rect.opacity}
            />
          ))}
        </svg>

        <div className="hidden md:flex items-center gap-2 font-mono text-[10px] tracking-[0.06em] uppercase text-[#7A7A7A] shrink-0">
          <span className={active ? "text-[#50EBFF]" : "text-[#8C95A2]"}>
            {active ? "SIGNAL: BOOST_ENGAGED" : "SIGNAL: STANDBY_CLEAN"}
          </span>
          <span className="text-[#2C3A4C]">/</span>
          <span className="text-[#8C95A2]">ZERO_DRIVER</span>
        </div>
      </div>
    </div>
  );
}

interface TweakMatrixTileProps {
  index: 1 | 2 | 3 | 4;
  enabled: boolean;
}

const DIGIT_BITMAPS: Record<1 | 2 | 3 | 4, string[]> = {
  1: [
    ".##..",
    "###..",
    ".##..",
    ".##..",
    ".##..",
    "####.",
  ],
  2: [
    ".###.",
    "#...#",
    "...#.",
    "..#..",
    ".#...",
    "#####",
  ],
  3: [
    "####.",
    "....#",
    ".###.",
    "....#",
    "#...#",
    ".###.",
  ],
  4: [
    "...#.",
    "..##.",
    ".#.#.",
    "#####",
    "...#.",
    "...#.",
  ],
};

/**
 * Compact architectural pixel-dither tile with crisp bitmap numeral (1. / 2. / 3. / 4.)
 * echoing the numbered vertical feature panels in the reference.
 */
export function TweakMatrixTile({ index, enabled }: TweakMatrixTileProps) {
  const bitmap = DIGIT_BITMAPS[index];
  const bgCells: { x: number; y: number; w: number; h: number; fill: string; opacity: number }[] = [];

  // Subtle top halftone texture band inside the 56x64 architectural tile
  for (let r = 0; r < 5; r++) {
    for (let c = 0; c < 10; c++) {
      const patternOn =
        index === 1
          ? c % 2 === 0
          : index === 2
            ? (c + r) % 2 === 0
            : index === 3
              ? (c + r * 2) % 3 === 0
              : r % 2 === 0 && c % 2 === 1;
      if (patternOn) {
        bgCells.push({
          x: 4 + c * 5,
          y: 4 + r * 4.5,
          w: index === 1 ? 2.2 : 3,
          h: 3,
          fill: enabled ? "#50EBFF" : "#34465C",
          opacity: enabled ? (r < 2 ? 0.72 : 0.34) : 0.48,
        });
      }
    }
  }

  const numeralCells: { x: number; y: number }[] = [];
  bitmap.forEach((rowStr, rIdx) => {
    for (let cIdx = 0; cIdx < rowStr.length; cIdx++) {
      if (rowStr[cIdx] === "#") {
        numeralCells.push({
          x: 10 + cIdx * 4.5,
          y: 32 + rIdx * 4.5,
        });
      }
    }
  });
  // Pixel period "."
  numeralCells.push({ x: 35, y: 32 + 5 * 4.5 });

  return (
    <svg
      width="56"
      height="64"
      viewBox="0 0 56 64"
      fill="none"
      aria-hidden="true"
      className="shrink-0 rounded-[3px] border border-[#1C2633] bg-[#0F141B]"
    >
      {/* Graphite Navy diagonal corner block */}
      <rect x="0" y="0" width="56" height="27" fill="#161E29" />
      <line x1="0" y1="27.5" x2="56" y2="27.5" stroke="#1C2633" strokeWidth="1" />
      {bgCells.map((cell, i) => (
        <rect
          key={`b-${i}`}
          x={cell.x}
          y={cell.y}
          width={cell.w}
          height={cell.h}
          fill={cell.fill}
          fillOpacity={cell.opacity}
        />
      ))}
      {numeralCells.map((cell, i) => (
        <rect
          key={`n-${i}`}
          x={cell.x}
          y={cell.y}
          width="3.7"
          height="3.7"
          fill={enabled ? "#F5F5F5" : "#7A8490"}
        />
      ))}
    </svg>
  );
}
