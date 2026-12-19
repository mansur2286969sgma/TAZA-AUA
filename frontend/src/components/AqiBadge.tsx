import { colorForAqi, inkForAqi } from "@/lib/format";

export function AqiBadge({ aqi, size = "md" }: { aqi: number | null | undefined; size?: "sm" | "md" | "lg" }) {
  const sizes = {
    sm: "h-8 w-8 text-xs",
    md: "h-11 w-11 text-sm",
    lg: "h-20 w-20 text-3xl sm:h-28 sm:w-28 sm:text-4xl",
  };
  return (
    <span
      className={`grid shrink-0 place-items-center rounded-full font-bold tabular-nums ${sizes[size]}`}
      style={{
        background: colorForAqi(aqi),
        color: inkForAqi(aqi),
        boxShadow: `0 0 0 ${size === "lg" ? 8 : 3}px ${colorForAqi(aqi)}33`,
      }}
    >
      {aqi === null || aqi === undefined ? "—" : Math.round(aqi)}
    </span>
  );
}
