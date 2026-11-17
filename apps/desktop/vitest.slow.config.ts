import { defineConfig } from "vitest/config";

/**
 * Timing-sensitive and corpus tests, run one file at a time so CPU contention from other
 * test files cannot skew the render budget. Used by `pnpm test:bench` / `pnpm test:corpus`.
 */
export default defineConfig({
  test: {
    environment: "node",
    include: ["src/**/*.bench.test.ts", "src/**/corpus.test.ts"],
    fileParallelism: false,
  },
});
