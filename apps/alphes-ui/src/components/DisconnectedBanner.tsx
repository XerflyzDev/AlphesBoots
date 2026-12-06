import { AlertTriangle, RefreshCw } from "lucide-react";
import type { Copy } from "../i18n/strings";

interface DisconnectedBannerProps {
  copy: Copy["engine"];
  errorDetail: string | null;
  retrying: boolean;
  onRetry: () => void;
}

export function DisconnectedBanner({
  copy,
  errorDetail,
  retrying,
  onRetry,
}: DisconnectedBannerProps) {
  return (
    <div
      role="alert"
      className="flex flex-col gap-3 rounded-[4px] border border-[#5E4316] bg-[#21190C] px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
    >
      <div className="flex items-start gap-3 min-w-0">
        <AlertTriangle
          size={17}
          strokeWidth={1.75}
          className="mt-0.5 shrink-0 text-[#F5B749]"
        />
        <div className="min-w-0">
          <div className="text-[13px] font-medium text-[#FCD581]">
            {copy.disconnectedTitle}
          </div>
          <p className="mt-0.5 text-[12px] text-[#E6C98A] leading-relaxed">
            {copy.disconnectedBody}
          </p>
          {errorDetail && (
            <p className="mt-1 font-mono text-[11px] text-[#D4B06A] break-all">
              {errorDetail}
            </p>
          )}
        </div>
      </div>
      <button
        type="button"
        disabled={retrying}
        onClick={onRetry}
        className="inline-flex shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-[4px] border border-[#F5F5F5] bg-[#F5F5F5] px-3.5 py-1.5 text-[12px] font-medium text-[#0D0D0D] transition-colors duration-150 hover:bg-[#E2E6EC] active:bg-[#D0D6DF] disabled:cursor-not-allowed disabled:opacity-55"
      >
        <RefreshCw
          size={13}
          strokeWidth={1.85}
          className={retrying ? "animate-spin" : ""}
        />
        {retrying ? copy.retrying : copy.retry}
      </button>
    </div>
  );
}
