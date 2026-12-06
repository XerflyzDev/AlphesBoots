interface SwitchControlProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  ariaLabel: string;
}

export function SwitchControl({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
}: SwitchControlProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-[3px] border transition-colors duration-150 ease-out disabled:cursor-not-allowed disabled:opacity-45 ${
        checked
          ? "border-[#50EBFF] bg-[#10262D] hover:bg-[#14333C]"
          : "border-[#2A3748] bg-[#12161C] hover:border-[#3A4B61] hover:bg-[#18202B]"
      }`}
    >
      <span
        className={`pointer-events-none block h-4 w-4 rounded-[2px] transition-transform duration-150 ease-out ${
          checked
            ? "translate-x-[22px] bg-[#50EBFF]"
            : "translate-x-[3px] bg-[#7A7A7A]"
        }`}
      />
    </button>
  );
}
