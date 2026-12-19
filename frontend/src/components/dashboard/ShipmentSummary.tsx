import { Clock, Layers, Package, Route, Ship, Truck } from "lucide-react";

interface Props {
  refCode: string;
  routeTitle: string;
  portDetail: string;
  cargoHeadline: string;
  cargoDetail: string;
  transportMode: string;
  distanceDetail: string;
  modeKind?: "road" | "sea" | "multimodal";
  etaHeadline: string;
  etaDetail: string;
  labels: {
    summaryTitle: string;
    cardRoute: string;
    cardCargo: string;
    cardMode: string;
    cardEta: string;
  };
}

export default function ShipmentSummary({
  refCode,
  routeTitle,
  portDetail,
  cargoHeadline,
  cargoDetail,
  transportMode,
  distanceDetail,
  modeKind = "sea",
  etaHeadline,
  etaDetail,
  labels,
}: Props) {
  const ModeIcon = modeKind === "road" ? Truck : modeKind === "multimodal" ? Layers : Ship;

  const cards = [
    {
      key: "route",
      Icon: Route,
      category: labels.cardRoute,
      title: routeTitle,
      detail: portDetail,
    },
    {
      key: "cargo",
      Icon: Package,
      category: labels.cardCargo,
      title: cargoHeadline,
      detail: cargoDetail,
    },
    {
      key: "mode",
      Icon: ModeIcon,
      category: labels.cardMode,
      title: transportMode,
      detail: distanceDetail,
    },
    {
      key: "eta",
      Icon: Clock,
      category: labels.cardEta,
      title: etaHeadline,
      detail: etaDetail,
    },
  ];

  return (
    <section className="flex w-full flex-col gap-3">
      <div className="flex w-full items-center justify-between gap-3">
        <h2 className="text-xl font-semibold tracking-[-0.02em] text-[#f5f5f7] md:text-2xl">
          {labels.summaryTitle}
        </h2>
        <span className="font-mono-num inline-flex items-center gap-1.5 rounded-full bg-white/[0.08] px-3 py-1 text-xs text-white/80">
          <span className="h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
          <span>{refCode}</span>
        </span>
      </div>

      <div className="grid w-full grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {cards.map(({ key, Icon, category, title, detail }) => (
          <div key={key} className="glass glass-spec flex flex-col items-start gap-2 p-5">
            <div className="flex items-center gap-2 text-xs text-[var(--text-muted)]">
              <Icon className="h-4 w-4 text-[var(--accent)]" aria-hidden="true" />
              <span className="font-mono-num tracking-[0.06em]">{category}</span>
            </div>
            <p className="text-lg font-semibold tracking-[-0.02em] text-[#f5f5f7]">{title}</p>
            <p className="line-clamp-1 text-xs text-[var(--text-secondary)]">{detail}</p>
          </div>
        ))}
      </div>
    </section>
  );
}
