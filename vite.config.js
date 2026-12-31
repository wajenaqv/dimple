import { defineConfig } from "vite";

// Tauri expects a fixed port and fails if it is taken
export default defineConfig({
  clearScreen: false,
  server: { port: 5340, strictPort: true },
  // two pages: the full window and the quick panel
  build: { target: "es2022", rolldownOptions: { input: ["index.html", "panel.html"] } },
});
