// Waits until the backend has collected data, so tests never race the first collector run.
export default async function globalSetup() {
  const base = process.env.E2E_BASE_URL ?? "http://localhost:3000";
  const deadline = Date.now() + 180_000;
  let last = "";
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`${base}/api/backend/status`);
      if (res.ok) {
        const status = await res.json();
        if (status.lastRun?.okCities === 18) {
          if (!status.ai?.enabled || !status.telegram?.enabled) {
            throw new Error(
              "E2E tests expect the fake AI and Telegram from compose.e2e.yml " +
                "(docker compose -f compose.yml -f compose.e2e.yml up), but the backend reports " +
                `ai=${status.ai?.enabled} telegram=${status.telegram?.enabled}.`,
            );
          }
          return;
        }
        last = JSON.stringify(status.lastRun);
      } else {
        last = `HTTP ${res.status}`;
      }
    } catch (e) {
      if (e instanceof Error && e.message.startsWith("E2E tests expect")) throw e;
      last = String(e);
    }
    await new Promise((r) => setTimeout(r, 2000));
  }
  throw new Error(`Stack did not become ready in time. Last status: ${last}`);
}
