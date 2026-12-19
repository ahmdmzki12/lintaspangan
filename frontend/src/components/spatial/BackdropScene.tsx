/**
 * Calm dark architectural backdrop: solid #0a0b0e canvas with subtle aligned
 * vertical structural guide rails and a single ultra-soft zenith tint (no clashing multi-color blobs).
 */
export default function BackdropScene() {
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 -z-10 select-none overflow-hidden bg-[var(--bg)]"
    >
      {/* Subtle single-tone zenith illumination (no multi-color gradient clash) */}
      <div
        className="absolute left-1/2 top-[-220px] h-[420px] w-[780px] -translate-x-1/2 rounded-full bg-[#64d2ff] opacity-[0.06]"
        style={{ filter: "blur(120px)" }}
      />

      {/* Aligned vertical structural guide rails matching max-w-7xl container */}
      <div className="mx-auto h-full w-full max-w-7xl px-4 md:px-8">
        <div className="h-full w-full border-x border-white/[0.06]" />
      </div>
    </div>
  );
}
