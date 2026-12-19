interface BrandIconProps {
  size?: number;
  className?: string;
}

/**
 * Clean geometric brand mark for Lintas Pangan:
 * Dual archipelago cargo peaks bridged by a cyan corridor trajectory beacon.
 */
export default function BrandIcon({ size = 24, className = "" }: BrandIconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      className={className}
    >
      <path d="M4 21.5L14.2 6.5L19 14.4L12 24H4V21.5Z" fill="#F5F5F7" />
      <path d="M13.2 25.5L21 14L28 25.5H13.2Z" fill="#F5F5F7" fillOpacity="0.74" />
      <path
        d="M5 26C11.4 20.4 17.8 14.8 26.2 8.8"
        stroke="#64D2FF"
        strokeWidth="1.9"
        strokeLinecap="round"
      />
      <circle cx="26.8" cy="8.2" r="2.6" fill="#64D2FF" />
    </svg>
  );
}
