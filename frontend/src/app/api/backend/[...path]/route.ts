// Thin proxy so the browser never needs to know where the backend lives.
import { backendUrl } from "@/lib/api";

export const dynamic = "force-dynamic";

/** Passes the visitor's address on, so the backend can rate-limit AI requests per client. */
function forwardHeaders(request: Request): HeadersInit {
  const headers: Record<string, string> = { "content-type": "application/json" };
  // Caddy sets X-Forwarded-For to the real client address (incoming values from clients are not trusted).
  const client =
    request.headers.get("x-forwarded-for")?.split(",")[0]?.trim() || request.headers.get("x-real-ip")?.trim();
  if (client) headers["x-client-ip"] = client;
  return headers;
}

// Internal endpoints stay inside the Docker network (Prometheus scrapes the backend directly).
const PRIVATE = new Set(["metrics"]);

async function forward(request: Request, path: string[]) {
  if (PRIVATE.has(path[0])) return Response.json({ error: "Not found" }, { status: 404 });
  const search = new URL(request.url).search;
  const target = `${backendUrl}/${path.map(encodeURIComponent).join("/")}${search}`;
  try {
    const response = await fetch(target, {
      method: request.method,
      headers: forwardHeaders(request),
      body: request.method === "GET" ? undefined : await request.text(),
      cache: "no-store",
      signal: AbortSignal.timeout(120_000),
    });
    const headers = new Headers({ "content-type": response.headers.get("content-type") ?? "application/json" });
    const disposition = response.headers.get("content-disposition");
    if (disposition) headers.set("content-disposition", disposition);
    return new Response(response.body, { status: response.status, headers });
  } catch {
    return Response.json({ error: "Сервер данных недоступен" }, { status: 502 });
  }
}

type Ctx = { params: Promise<{ path: string[] }> };

export async function GET(request: Request, { params }: Ctx) {
  return forward(request, (await params).path);
}

export async function POST(request: Request, { params }: Ctx) {
  return forward(request, (await params).path);
}
