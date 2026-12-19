import type { Metadata, Viewport } from "next";
import Link from "next/link";

import { LangSwitch } from "@/components/LangSwitch";
import { t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";

import "./globals.css";

export const viewport: Viewport = { themeColor: "#0b1220" };

export async function generateMetadata(): Promise<Metadata> {
  const lang = await getLang();
  if (lang === "kk")
    return {
      metadataBase: new URL(process.env.SITE_URL ?? "http://localhost:3000"),
      title: "Taza Aua — Қазақстандағы ауа сапасы",
      description: "Қазақстан қалаларындағы ауа сапасының картасы: AQI, PM2.5, болжам және ЖИ-кеңесші.",
    };
  return lang === "en"
    ? {
        metadataBase: new URL(process.env.SITE_URL ?? "http://localhost:3000"),
        title: "Taza Aua — air quality in Kazakhstan",
        description: "Air quality map for Kazakhstan cities: AQI, PM2.5, forecast and an AI advisor.",
      }
    : {
        metadataBase: new URL(process.env.SITE_URL ?? "http://localhost:3000"),
        title: "Taza Aua — качество воздуха в Казахстане",
        description: "Карта качества воздуха в городах Казахстана: AQI, PM2.5, прогноз и ИИ-советник.",
      };
}

export default async function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  const lang = await getLang();
  const dict = t(lang);
  const nav = [
    { href: "/", label: dict.nav.map },
    { href: "/ranking", label: dict.nav.ranking },
    { href: "/compare", label: dict.nav.compare },
    { href: "/about", label: dict.nav.about },
  ];
  return (
    <html lang={lang}>
      <body className="font-sans text-slate-200 antialiased">
        <header className="sticky top-0 z-[1000] border-b border-line/70 bg-ink/80 backdrop-blur">
          {/* Phone: logo + language on the first row, navigation as a full-width second row. */}
          <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-x-3 gap-y-2 px-4 py-3">
            <Link href="/" className="flex items-center gap-2.5">
              <span className="grid h-8 w-8 place-items-center rounded-lg bg-accent/15 text-lg">🌬️</span>
              <span className="leading-tight">
                <span className="block font-semibold tracking-tight text-white">Taza Aua</span>
                <span className="hidden text-[11px] text-muted sm:block">{dict.brandTagline}</span>
              </span>
            </Link>
            <nav className="order-last -mx-2 flex w-[calc(100%+1rem)] gap-0.5 overflow-x-auto text-sm sm:order-none sm:mx-0 sm:ml-auto sm:w-auto sm:gap-1">
              {nav.map((item) => (
                <Link
                  key={item.href}
                  href={item.href}
                  className="whitespace-nowrap rounded-lg px-2 py-1.5 text-slate-300 transition hover:bg-white/5 hover:text-white sm:px-3"
                >
                  {item.label}
                </Link>
              ))}
            </nav>
            <div className="ml-auto sm:ml-0">
              <LangSwitch lang={lang} />
            </div>
          </div>
        </header>
        <main className="mx-auto max-w-7xl px-4 py-6">{children}</main>
        <footer className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-2 px-4 pb-8 pt-4 text-xs text-muted">
          <span>{dict.footer}</span>
          <span className="flex gap-3">
            {/* Proxied backend HTML (Swagger UI), not a Next.js page — a full page load is intended. */}
            {/* eslint-disable-next-line @next/next/no-html-link-for-pages */}
            <a href="/api/backend/docs" className="hover:text-white">
              API
            </a>
            <Link href="/status" className="hover:text-white">
              {dict.nav.status}
            </Link>
            <a href="https://github.com/mansur2286969sgma/TAZA-AUA" className="hover:text-white">
              GitHub
            </a>
          </span>
        </footer>
      </body>
    </html>
  );
}
