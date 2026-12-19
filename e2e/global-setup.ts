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
        if (status.lastRun?.okCities === 18) return;
        last = JSON.stringify(status.lastRun);
      } else {
        last = `HTTP ${res.status}`;
      }
    } catch (e) {
      last = String(e);
    }
    await new Promise((r) => setTimeout(r, 2000));
  }
  throw new Error(`Stack did not become ready in time. Last status: ${last}`);
}
