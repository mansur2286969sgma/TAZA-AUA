"use client";

import "leaflet/dist/leaflet.css";

import { useEffect, useRef } from "react";
import type { Map as LeafletMap, Marker } from "leaflet";

import { colorForAqi, fmt, inkForAqi } from "@/lib/format";
import { cityName, regionName, t, type Lang } from "@/lib/i18n";
import type { CityCard } from "@/lib/types";

interface Props {
  cities: CityCard[];
  selected: string | null;
  onSelect: (slug: string) => void;
  lang: Lang;
}

function escapeHtml(s: string) {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

export function CityMap({ cities, selected, onSelect, lang }: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<LeafletMap | null>(null);
  const markersRef = useRef<Map<string, Marker>>(new Map());
  const onSelectRef = useRef(onSelect);

  useEffect(() => {
    onSelectRef.current = onSelect;
  }, [onSelect]);

  // Create the map and markers once (Leaflet needs `window`, so it is loaded lazily).
  useEffect(() => {
    let cancelled = false;
    const markers = markersRef.current;
    (async () => {
      const L = (await import("leaflet")).default;
      if (cancelled || !containerRef.current || mapRef.current) return;
      const map = L.map(containerRef.current, { zoomControl: true, attributionControl: true }).setView([48.3, 67.5], 5);
      L.tileLayer("https://{s}.basemaps.cartocdn.com/dark_all/{z}/{x}/{y}{r}.png", {
        attribution:
          '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> &copy; <a href="https://carto.com/">CARTO</a>',
        subdomains: "abcd",
        maxZoom: 12,
      }).addTo(map);
      mapRef.current = map;

      for (const c of cities) {
        const aqi = c.current?.aqi ?? null;
        const size = aqi !== null && aqi > 150 ? 40 : 34;
        const icon = L.divIcon({
          className: "",
          html: `<div class="aqi-pin" style="width:${size}px;height:${size}px;background:${colorForAqi(aqi)};color:${inkForAqi(aqi)}">${aqi === null ? "—" : Math.round(aqi)}</div>`,
          iconSize: [size, size],
          iconAnchor: [size / 2, size / 2],
        });
        const dict = t(lang);
        const name = cityName(c, lang);
        const popup = `
          <div style="min-width:180px">
            <div style="font-weight:600;font-size:14px">${escapeHtml(name)}</div>
            <div style="color:#8a9bbd;font-size:12px;margin-bottom:6px">${escapeHtml(regionName(c, lang))}</div>
            <div>AQI <b>${aqi === null ? "—" : Math.round(aqi)}</b> · ${escapeHtml(c.current ? dict.levels[c.current.category.key] : dict.noData)}</div>
            <div style="font-size:12px;color:#cbd5e1">PM2.5: ${fmt(c.current?.pm25, 1, lang)} ${dict.units.ugm3}</div>
            <a href="/city/${c.slug}" style="display:inline-block;margin-top:8px;color:#5eead4">${dict.home.more}</a>
          </div>`;
        const marker = L.marker([c.lat, c.lon], { icon, title: name, riseOnHover: true })
          .bindPopup(popup)
          .on("click", () => onSelectRef.current(c.slug))
          .addTo(map);
        markers.set(c.slug, marker);
      }
    })();
    return () => {
      cancelled = true;
      mapRef.current?.remove();
      mapRef.current = null;
      markers.clear();
    };
  }, [cities, lang]);

  // Fly to the city picked in the list.
  useEffect(() => {
    if (!selected || !mapRef.current) return;
    const marker = markersRef.current.get(selected);
    if (!marker) return;
    mapRef.current.flyTo(marker.getLatLng(), 7, { duration: 0.8 });
    marker.openPopup();
  }, [selected]);

  return <div ref={containerRef} className="h-full min-h-[420px] w-full rounded-2xl" aria-label="Карта городов" />;
}
