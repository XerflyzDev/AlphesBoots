import { useId } from "react";

interface BrandMarkProps {
  active?: boolean;
  size?: number;
}

/**
 * Official AlphesBoots brand emblem — Concept 05: Prism Grid Core.
 * Exact vector geometry from concept-05.svg (Idle: open cyan Λ + neutral halftone)
 * and concept-05-active.svg (Boost Active: closed overclocked Δ + lit cyan halftone + cyan ring).
 */
export function BrandMark({ active = false, size = 28 }: BrandMarkProps) {
  const gradId = useId();

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      className="shrink-0"
    >
      {active && (
        <defs>
          <linearGradient
            id={gradId}
            x1="32"
            y1="0"
            x2="32"
            y2="64"
            gradientUnits="userSpaceOnUse"
          >
            <stop offset="0%" stopColor="#13333D" />
            <stop offset="100%" stopColor="#0D0D0D" />
          </linearGradient>
        </defs>
      )}

      {/* Outer Rounded Hardware Housing */}
      {active ? (
        <rect
          x="1.25"
          y="1.25"
          width="61.5"
          height="61.5"
          rx="10"
          fill={`url(#${gradId})`}
          stroke="#50EBFF"
          strokeWidth="2.5"
        />
      ) : (
        <rect
          x="1"
          y="1"
          width="62"
          height="62"
          rx="10"
          fill="#0D0D0D"
          stroke="#263345"
          strokeWidth="2"
        />
      )}

      {/* Inner Octagonal Core Chamber */}
      <path
        d="M23 15H41L49 23V41L41 49H23L15 41V23L23 15Z"
        fill={active ? "#10262D" : "#1C2633"}
        fillOpacity={active ? 1 : 0.45}
      />

      {/* Chamfered Octagonal Hardware Frame */}
      <path
        d="M20 8H38V15H23L15 23V41L23 49H41L49 41V26H56V44L44 56H20L8 44V20L20 8Z"
        fill="#F5F5F5"
      />

      {/* Halftone Pixel-Matrix Top-Right Corner */}
      <rect x="40" y="8" width="4" height="4" fill={active ? "#50EBFF" : "#7A7A7A"} />
      <rect x="44" y="12" width="4" height="4" fill={active ? "#50EBFF" : "#7A7A7A"} />
      <rect x="48" y="16" width="4" height="4" fill={active ? "#50EBFF" : "#7A7A7A"} />
      <rect x="52" y="20" width="4" height="4" fill={active ? "#50EBFF" : "#7A7A7A"} />
      <rect x="48" y="8" width="4" height="4" fill="#50EBFF" />
      <rect x="52" y="12" width="4" height="4" fill="#50EBFF" />
      <rect
        x="40"
        y="16"
        width="4"
        height="4"
        fill={active ? "#50EBFF" : "#1C2633"}
        fillOpacity={active ? 0.55 : 1}
      />

      {/* Central Aperture Core: Idle open Λ chevron -> Boost Active closed overclocked Δ */}
      {active ? (
        <path
          fillRule="evenodd"
          clipRule="evenodd"
          d="M32 19L44 42H20L32 19ZM32 30L28.5 37H35.5L32 30Z"
          fill="#50EBFF"
        />
      ) : (
        <path
          d="M32 20L43 41H37L32 31L27 41H21L32 20Z"
          fill="#50EBFF"
        />
      )}
    </svg>
  );
}
