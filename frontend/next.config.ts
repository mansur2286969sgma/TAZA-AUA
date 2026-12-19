import type { NextConfig } from "next";

const dev = process.env.NODE_ENV !== "production";

/** Content-Security-Policy: only our own scripts, map tiles from CARTO, nothing can frame the site. */
function csp(extra: { script?: string[]; style?: string[] } = {}) {
  const directives: Record<string, string[]> = {
    "default-src": ["'self'"],
    // Next.js injects inline bootstrap scripts; dev mode (React Refresh) also needs eval.
    "script-src": ["'self'", "'unsafe-inline'", ...(dev ? ["'unsafe-eval'"] : []), ...(extra.script ?? [])],
    "style-src": ["'self'", "'unsafe-inline'", ...(extra.style ?? [])],
    "img-src": ["'self'", "data:", "blob:", "https://*.basemaps.cartocdn.com"],
    "font-src": ["'self'", "data:"],
    "connect-src": ["'self'", ...(dev ? ["ws:"] : [])],
    "object-src": ["'none'"],
    "base-uri": ["'self'"],
    "form-action": ["'self'"],
    "frame-ancestors": ["'none'"],
  };
  return Object.entries(directives)
    .map(([key, values]) => `${key} ${values.join(" ")}`)
    .join("; ");
}

const securityHeaders = [
  { key: "X-Content-Type-Options", value: "nosniff" },
  { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
  { key: "X-Frame-Options", value: "DENY" },
  { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" },
];

const nextConfig: NextConfig = {
  output: "standalone",
  poweredByHeader: false,
  async headers() {
    return [
      { source: "/:path*", headers: [...securityHeaders, { key: "Content-Security-Policy", value: csp() }] },
      // Swagger UI (API docs) is loaded from jsDelivr. Later entries override earlier ones for the same key.
      {
        source: "/api/backend/docs",
        headers: [
          {
            key: "Content-Security-Policy",
            value: csp({ script: ["https://cdn.jsdelivr.net"], style: ["https://cdn.jsdelivr.net"] }),
          },
        ],
      },
    ];
  },
};

export default nextConfig;
