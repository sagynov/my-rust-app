import { defineConfig } from "vite";

export default defineConfig({
  server: {
    port: 5174,
    proxy: {
      "/api": {
        // API сам слушает под /api, префикс не срезаем
        target: "http://localhost:3000",
      },
    },
  },
});
