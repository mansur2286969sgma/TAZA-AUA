import { ErrorState } from "@/components/ErrorState";
import { HomeView } from "@/components/HomeView";
import { BackendError, getCities } from "@/lib/api";
import type { CityCard } from "@/lib/types";

export const dynamic = "force-dynamic";

export default async function HomePage() {
  let cities: CityCard[];
  try {
    cities = await getCities();
  } catch (e) {
    const message = e instanceof BackendError ? e.message : "Неизвестная ошибка";
    return <ErrorState title="Нет связи с сервером" message={message} />;
  }
  if (!cities.some((c) => c.current)) {
    return (
      <ErrorState
        title="Собираем данные…"
        message="Backend только что запустился и скачивает историю за 3 месяца по 18 городам. Обновите страницу через минуту."
      />
    );
  }
  return <HomeView cities={cities} />;
}
