import type { ReactNode } from "react";

export type BadgeTone = "cyan" | "amber" | "crimson" | "neutral" | "white";

interface StatusBadgeProps {
  tone?: BadgeTone;
  children: ReactNode;
  icon?: ReactNode;
  mono?: boolean;
  className?: string;
}

const TONE_STYLES: Record<BadgeTone, string> = {
  cyan:
    "bg-[#10262D] text-[#50EBFF] border-[#1F5B69]",
  white:
    "bg-[#1C2633] text-[#F5F5F5] border-[#314155]",
  amber:
    "bg-[#261C0E] text-[#FCD581] border-[#5E4316]",
  crimson:
    "bg-[#2A1216] text-[#FFA1AB] border-[#69242D]",
  neutral:
    "bg-[#141A22] text-[#B4BCC6] border-[#243040]",
};

export function StatusBadge({
  tone = "neutral",
  children,
  icon,
  mono = false,
  className = "",
}: StatusBadgeProps) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-[3px] border px-2 py-0.5 text-[11px] font-medium leading-4 tracking-[0.01em] whitespace-nowrap ${
        mono ? "font-mono tabular-nums" : ""
      } ${TONE_STYLES[tone]} ${className}`}
    >
      {icon}
      {children}
    </span>
  );
}
