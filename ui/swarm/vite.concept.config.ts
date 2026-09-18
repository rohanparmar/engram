import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";

export default defineConfig({
  build: {
    outDir: "../../.cache/swarm-concept-dist",
    emptyOutDir: true,
    rollupOptions: {
      input: {
        concept: fileURLToPath(new URL("./concept.html", import.meta.url)),
        film: fileURLToPath(new URL("./film.html", import.meta.url)),
        factory: fileURLToPath(new URL("./factory.html", import.meta.url)),
      },
    },
  },
});
