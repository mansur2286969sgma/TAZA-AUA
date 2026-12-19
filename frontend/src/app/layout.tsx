import type { Metadata } from "next";
import Link from "next/link";

import "./globals.css";

export const metadata: Metadata = {
  title: "Taza Aua — качество воздуха в Казахстане",
  description: "Карта качества воздуха в городах Казахстана: AQI, PM2.5, прогноз и ИИ-советник.",
};

const NAV = [
  { href: "/", label: "Карта" },
  { href: "/ranking", label: "Рейтинг" },
  { href: "/about", label: "О проекте" },
];

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="ru">
      <body className="font-sans text-slate-200 antialiased">
        <header className="sticky top-0 z-[1000] border-b border-line/70 bg-ink/80 backdrop-blur">
          <div className="mx-auto flex max-w-7xl items-center justify-between px-4 py-3">
            <Link href="/" className="flex items-center gap-2.5">
              <span className="grid h-8 w-8 place-items-center rounded-lg bg-accent/15 text-lg">🌬️</span>
              <span className="leading-tight">
                <span className="block font-semibold tracking-tight text-white">Taza Aua</span>
                <span className="hidden text-[11px] text-muted sm:block">таза ауа · чистый воздух</span>
              </span>
            </Link>
            <nav className="flex gap-0.5 text-sm sm:gap-1">
              {NAV.map((item) => (
                <Link
                  key={item.href}
                  href={item.href}
                  className="whitespace-nowrap rounded-lg px-2 py-1.5 text-slate-300 sm:px-3 transition hover:bg-white/5 hover:text-white"
                >
                  {item.label}
                </Link>
              ))}
            </nav>
          </div>
        </header>
        <main className="mx-auto max-w-7xl px-4 py-6">{children}</main>
        <footer className="mx-auto max-w-7xl px-4 pb-8 pt-4 text-xs text-muted">
          Данные: Open-Meteo Air Quality API (модель CAMS) · Карта: © OpenStreetMap, © CARTO · Не является медицинской
          рекомендацией.
        </footer>
      </body>
    </html>
  );
}
