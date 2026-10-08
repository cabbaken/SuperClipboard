import { defineConfig } from 'vitest/config';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  cacheDir: 'build/vite-cache',
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/env/**', '**/build/**'] } },
  build: { outDir: 'build/dist', emptyOutDir: true, target: 'es2022' },
  test: { include: ['tests/**/*.test.ts'], environment: 'node' },
});
