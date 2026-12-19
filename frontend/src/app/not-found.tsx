import { ErrorState } from "@/components/ErrorState";
import { t } from "@/lib/i18n";
import { getLang } from "@/lib/lang";

export default async function NotFound() {
  const dict = t(await getLang());
  return <ErrorState title={dict.errors.notFoundTitle} message={dict.errors.notFound} />;
}
