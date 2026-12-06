/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const hub = "http://127.0.0.1:8780";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      "/api": hub,
      "/bot": hub,
      "/invite": hub,
      "/avatars": hub,
      "/healthz": hub,
      "/ws": { target: hub, ws: true },
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test-setup.ts"],
  },
});
