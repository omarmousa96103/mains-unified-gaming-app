import type { NextConfig } from "next";

// Pictures, clips, API calls and live chat come from the API (or the picture storage), so those
// addresses are allowed; everything else has to come from the site itself.
const api = new URL(process.env.NEXT_PUBLIC_API_URL ?? "http://localhost:8080/api/v1").origin;
const dev = process.env.NODE_ENV === "development";
const csp = [
  "default-src 'self'",
  // Next.js puts small start-up scripts in the page, and so does our no-flash theme script.
  `script-src 'self' 'unsafe-inline'${dev ? " 'unsafe-eval'" : ""}`,
  "style-src 'self' 'unsafe-inline'",
  `img-src 'self' data: blob: https: ${api}`,
  `media-src 'self' blob: https: ${api}`,
  "font-src 'self' data:",
  `connect-src 'self' ${api} ${api.replace(/^http/, "ws")}${dev ? " ws:" : ""}`,
  "object-src 'none'",
  "base-uri 'self'",
  "form-action 'self'",
  "frame-ancestors 'none'",
].join("; ");

// The website is only the UI. All data and logic live in the Rust API,
// so later this same code can be bundled into the mobile apps (Tauri).
const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  async headers() {
    return [
      {
        source: "/:path*",
        headers: [
          { key: "Content-Security-Policy", value: csp },
          { key: "X-Frame-Options", value: "DENY" },
          { key: "X-Content-Type-Options", value: "nosniff" },
          // Reset and confirm links hold a secret in the address: never pass it on to other sites.
          { key: "Referrer-Policy", value: "same-origin" },
          { key: "Permissions-Policy", value: "camera=(), microphone=(), geolocation=()" },
        ],
      },
    ];
  },
};

export default nextConfig;
