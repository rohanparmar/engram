import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";

export default defineConfig({
  build: {
    outDir: "dist-concept",
    rollupOptions: {
      input: fileURLToPath(new URL("./concept.html", import.meta.url)),
    },
  },
});
