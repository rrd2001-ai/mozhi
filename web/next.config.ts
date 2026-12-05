import type { NextConfig } from "next";

// Static export: the web app is a pure client (like the Flutter app will be).
// All logic runs in the browser against the Rust API; no Next.js server.
const config: NextConfig = {
  output: "export",
  reactStrictMode: true,
  trailingSlash: true,
};

export default config;
