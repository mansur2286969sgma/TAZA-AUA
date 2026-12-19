// Thin proxy so the browser never needs to know where the backend lives.
import { backendUrl } from "@/lib/api";

export const dynamic = "force-dynamic";

async function forward(request: Request, path: string[]) {
  const search = new URL(request.url).search;
  const target = `${backendUrl}/${path.map(encodeURIComponent).join("/")}${search}`;
  try {
    const response = await fetch(target, {
      method: request.method,
      headers: { "content-type": "application/json" },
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
