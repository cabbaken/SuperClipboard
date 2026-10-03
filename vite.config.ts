import { defineConfig } from 'vitest/config';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  cacheDir: 'env/vite-cache',
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/env/**'] } },
  build: { outDir: 'env/dist', emptyOutDir: true, target: 'es2022' },
  test: { include: ['tests/**/*.test.ts'], environment: 'node' },
});
