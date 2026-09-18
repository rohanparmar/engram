import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";

export default defineConfig({
  build: {
    outDir: "../../.cache/swarm-concept-dist",
    emptyOutDir: true,
    rollupOptions: {
      input: fileURLToPath(new URL("./concept.html", import.meta.url)),
    },
  },
});
