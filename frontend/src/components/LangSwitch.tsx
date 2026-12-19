"use client";

import { useRouter } from "next/navigation";
import { useTransition } from "react";

import { setLang } from "@/app/actions";
import { LANG_LABELS, LANGS, type Lang } from "@/lib/i18n";

export function LangSwitch({ lang }: { lang: Lang }) {
  const router = useRouter();
  const [pending, startTransition] = useTransition();

  function choose(next: Lang) {
    if (next === lang) return;
    startTransition(async () => {
      await setLang(next);
      router.refresh();
    });
  }

  return (
    <div
      className={`flex rounded-lg border border-line p-0.5 text-xs ${pending ? "opacity-60" : ""}`}
      role="group"
      aria-label="Language"
    >
      {LANGS.map((l) => (
        <button
          key={l}
          onClick={() => choose(l)}
          aria-pressed={l === lang}
          className={`rounded-md px-2 py-1 font-medium transition ${
            l === lang ? "bg-accent/20 text-white" : "text-muted hover:text-white"
          }`}
        >
          {LANG_LABELS[l]}
        </button>
      ))}
    </div>
  );
}
