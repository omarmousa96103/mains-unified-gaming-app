import type { NextConfig } from "next";

// The website is only the UI. All data and logic live in the Rust API,
// so later this same code can be bundled into the mobile apps (Tauri).
const nextConfig: NextConfig = {
  reactStrictMode: true,
};

export default nextConfig;
