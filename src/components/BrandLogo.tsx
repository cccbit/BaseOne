export function BrandLogo({ size = 24 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      className="shrink-0"
    >
      <rect x="2" y="2" width="28" height="28" rx="7" fill="var(--brand)" />
      <rect x="8" y="8" width="7" height="7" rx="1.6" fill="#FFFFFF" />
      <rect x="17" y="8" width="7" height="7" rx="1.6" fill="#93C5FD" />
      <rect x="8" y="17" width="7" height="7" rx="1.6" fill="#93C5FD" />
      <rect x="17" y="17" width="7" height="7" rx="1.6" fill="#FFFFFF" />
      <circle cx="16" cy="16" r="1.6" fill="var(--brand)" />
    </svg>
  );
}
