import { ErrorState } from "@/components/ErrorState";

export default function NotFound() {
  return <ErrorState title="Страница не найдена" message="Такой страницы нет. Вернитесь на карту." />;
}
