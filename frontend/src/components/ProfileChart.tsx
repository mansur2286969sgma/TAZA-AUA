import { fmt } from "@/lib/format";

const W = 900;
const H = 200;
const PAD = { left: 38, right: 10, top: 14, bottom: 26 };
const WHO = 15;

/** Average PM2.5 by local hour over the last 30 days. */
export function ProfileChart({ profile }: { profile: (number | null)[] }) {
  const values = profile.map((v) => v ?? 0);
  const max = Math.max(WHO * 1.5, ...values) * 1.1;
  const innerW = W - PAD.left - PAD.right;
  const innerH = H - PAD.top - PAD.bottom;
  const step = innerW / 24;
  const y = (v: number) => PAD.top + innerH - (v / max) * innerH;
  const peak = values.indexOf(Math.max(...values));
  const low = values.indexOf(Math.min(...values.filter((v) => v > 0)));

  return (
    <div>
      <div className="overflow-x-auto">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          className="w-full min-w-[640px]"
          role="img"
          aria-label="Средний PM2.5 по часам суток"
        >
          {profile.map((v, h) => {
            if (v === null) return null;
            const isPeak = h === peak;
            return (
              <g key={h}>
                <rect
                  x={PAD.left + h * step + 3}
                  y={y(v)}
                  width={step - 6}
                  height={PAD.top + innerH - y(v)}
                  rx="3"
                  fill={v > WHO ? (isPeak ? "#f97316" : "#f9731688") : "#22c55e99"}
                />
                {isPeak && (
                  <text
                    x={PAD.left + h * step + step / 2}
                    y={y(v) - 4}
                    textAnchor="middle"
                    fontSize="11"
                    fill="#fdba74"
                  >
                    {fmt(v, 0)}
                  </text>
                )}
              </g>
            );
          })}
          <line x1={PAD.left} x2={W - PAD.right} y1={y(WHO)} y2={y(WHO)} stroke="#5eead4" strokeDasharray="5 4" />
          <text x={W - PAD.right} y={y(WHO) - 5} textAnchor="end" fontSize="10" fill="#5eead4">
            норма ВОЗ (сутки) 15 мкг/м³
          </text>
          {Array.from({ length: 24 }, (_, h) =>
            h % 3 === 0 ? (
              <text
                key={h}
                x={PAD.left + h * step + step / 2}
                y={H - 8}
                textAnchor="middle"
                fontSize="10"
                fill="#8a9bbd"
              >
                {String(h).padStart(2, "0")}:00
              </text>
            ) : null,
          )}
        </svg>
      </div>
      {values.some((v) => v > 0) && (
        <p className="mt-2 text-sm text-muted">
          Пик загрязнения обычно около <b className="text-white">{String(peak).padStart(2, "0")}:00</b>, чище всего
          около <b className="text-white">{String(low).padStart(2, "0")}:00</b>. В отопительный сезон вечерний пик часто
          связан с печным отоплением и безветрием.
        </p>
      )}
    </div>
  );
}
