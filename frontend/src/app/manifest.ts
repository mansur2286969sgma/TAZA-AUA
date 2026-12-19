import type { MetadataRoute } from "next";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Taza Aua — air quality in Kazakhstan",
    short_name: "Taza Aua",
    description: "AQI, PM2.5, forecast and AI advice for 18 cities of Kazakhstan.",
    start_url: "/",
    display: "standalone",
    background_color: "#0b1220",
    theme_color: "#0b1220",
    icons: [{ src: "/icon.svg", sizes: "any", type: "image/svg+xml", purpose: "any" }],
  };
}
