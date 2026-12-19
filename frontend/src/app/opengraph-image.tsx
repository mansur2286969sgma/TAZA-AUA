import { ImageResponse } from "next/og";

export const alt = "Taza Aua — air quality in Kazakhstan";
export const size = { width: 1200, height: 630 };
export const contentType = "image/png";

const LEVELS = ["#22c55e", "#eab308", "#f97316", "#ef4444", "#a855f7", "#7f1d1d"];

export default function OpengraphImage() {
  return new ImageResponse(
    <div
      style={{
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        justifyContent: "center",
        padding: 80,
        background: "linear-gradient(135deg, #0b1220 0%, #10233a 60%, #1b1236 100%)",
        color: "white",
        fontFamily: "sans-serif",
      }}
    >
      <div style={{ fontSize: 96, fontWeight: 700, letterSpacing: -2 }}>Taza Aua</div>
      <div style={{ fontSize: 40, color: "#5eead4", marginTop: 8 }}>Air quality in Kazakhstan</div>
      <div style={{ fontSize: 30, color: "#8a9bbd", marginTop: 24 }}>
        AQI · PM2.5 · 4-day forecast · smog calendar · AI advisor
      </div>
      <div style={{ display: "flex", gap: 16, marginTop: 56 }}>
        {LEVELS.map((c) => (
          <div key={c} style={{ width: 120, height: 18, borderRadius: 9, background: c }} />
        ))}
      </div>
    </div>,
    size,
  );
}
