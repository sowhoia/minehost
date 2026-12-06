import { defineConfig } from "vitest/config";

// Отдельный конфиг, без плагина SvelteKit: тесты покрывают чистые модули
// `src/lib/*.ts`, компоненты им не нужны — так прогон остаётся быстрым.
export default defineConfig({
  test: {
    include: ["src/lib/**/*.test.ts"],
    environment: "node",
  },
});
