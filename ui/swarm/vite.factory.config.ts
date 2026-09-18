import { defineConfig, mergeConfig } from "vite";
import concept from "./vite.concept.config.ts";

// Offline frame capture must not reload midway through a source edit.
export default mergeConfig(
  concept,
  defineConfig({
    server: { hmr: false, watch: null },
    build: { outDir: "../../.cache/swarm-factory-dist" },
  }),
);
