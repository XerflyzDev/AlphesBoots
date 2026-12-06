import type { Lang } from "../types/ipc";

export function formatRamGb(ramMb: number): string {
  if (!ramMb || ramMb <= 0) return "—";
  const gb = ramMb / 1024;
  return gb >= 10 ? `${Math.round(gb)} GB` : `${gb.toFixed(1)} GB`;
}

export function formatTimestamp(unixMs: number | null, lang: Lang): string {
  if (!unixMs) return "—";
  try {
    return new Intl.DateTimeFormat(lang === "th" ? "th-TH" : "en-US", {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    }).format(new Date(unixMs));
  } catch {
    return "—";
  }
}

export function normalizeExeInput(raw: string): string | null {
  const cleaned = raw.trim().toLowerCase();
  if (!cleaned) return null;
  if (cleaned.includes("\\") || cleaned.includes("/") || cleaned.includes(" ")) {
    return null;
  }
  const withExt = cleaned.endsWith(".exe") ? cleaned : `${cleaned}.exe`;
  if (!/^[a-z0-9._-]+\.exe$/.test(withExt) || withExt === ".exe") {
    return null;
  }
  return withExt;
}
