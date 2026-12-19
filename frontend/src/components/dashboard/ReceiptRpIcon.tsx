import type { SVGProps } from "react";

/**
 * Lucide-aligned 24x24 outline receipt icon displaying "Rp" (Rupiah) instead of "$".
 */
export default function ReceiptRpIcon({
  className = "h-4 w-4",
  ...props
}: SVGProps<SVGSVGElement>) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      {...props}
    >
      {/* Receipt silhouette */}
      <path d="M4 2v20l2-1 2 1 2-1 2 1 2-1 2 1 2-1 2 1V2l-2 1-2-1-2 1-2-1-2 1-2-1-2 1Z" />
      {/* "R" */}
      <path d="M7.2 15.2V8.5h2.1a1.6 1.6 0 0 1 0 3.2H7.2" strokeWidth={1.75} />
      <path d="M9.4 11.7l1.9 3.5" strokeWidth={1.75} />
      {/* "p" */}
      <path d="M13.6 16.8v-6.3h1.8a1.6 1.6 0 0 1 0 3.2h-1.8" strokeWidth={1.75} />
    </svg>
  );
}
