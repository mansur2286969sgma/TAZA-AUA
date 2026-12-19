import { ErrorState } from "@/components/ErrorState";
import { HomeView } from "@/components/HomeView";
import { getCities } from "@/lib/api";
import { t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";
import type { CityCard } from "@/lib/types";

export const dynamic = "force-dynamic";

export default async function HomePage() {
  const lang = await getLang();
  const dict = t(lang);
  let cities: CityCard[];
  try {
    cities = await getCities();
  } catch {
    return <ErrorState title={dict.errors.offlineTitle} message={dict.errors.offline} />;
  }
  if (!cities.some((c) => c.current)) {
    return <ErrorState title={dict.errors.loadingTitle} message={dict.errors.loading} />;
  }
  return <HomeView cities={cities} lang={lang} />;
}
