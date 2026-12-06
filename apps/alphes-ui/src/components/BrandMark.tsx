interface BrandMarkProps {
  active?: boolean;
  size?: number;
}

/**
 * Asymmetric 4x4 modular pixel-block brand mark synchronized 1:1 with
 * crates/alphes-tray/src/icons.rs (Carbon Black #0D0D0D, Graphite Navy #1C2633,
 * Soft White #F5F5F5, Electric Cyan #50EBFF).
 */
export function BrandMark({ active = false, size = 26 }: BrandMarkProps) {
  const cyan = "#50EBFF";
  const white = "#F5F5F5";
  const navy = "#1C2633";

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      className="shrink-0"
    >
      <rect
        x="0.5"
        y="0.5"
        width="23"
        height="23"
        rx="2"
        fill="#0D0D0D"
        stroke={active ? cyan : "#2B394B"}
        strokeWidth="1"
      />
      {/* Row 0: cols 1,2 */}
      <rect x="8" y="4" width="4" height="4" fill={cyan} />
      <rect x="12" y="4" width="4" height="4" fill={cyan} />
      {/* Row 1: cols 0,1 */}
      <rect x="4" y="8" width="4" height="4" fill={active ? cyan : white} />
      <rect x="8" y="8" width="4" height="4" fill={white} />
      {/* Row 2: col 1 (core) + col 2 (Graphite Navy substrate matching tray icon) */}
      <rect x="8" y="12" width="4" height="4" fill={cyan} />
      <rect
        x="12"
        y="12"
        width="4"
        height="4"
        fill={active ? cyan : navy}
        opacity={active ? 0.45 : 1}
      />
      {/* Row 3: col 0 + col 3 */}
      <rect x="4" y="16" width="4" height="4" fill={active ? cyan : white} />
      <rect x="16" y="16" width="4" height="4" fill={cyan} />
    </svg>
  );
}
