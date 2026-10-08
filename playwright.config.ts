import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  fullyParallel: false,
  outputDir: 'build/test-results',
  reporter: [['list']],
  use: { baseURL: 'http://127.0.0.1:1421', viewport: { width: 1360, height: 900 }, trace: 'retain-on-failure' },
  webServer: { command: 'pnpm build && pnpm preview --port 1421', url: 'http://127.0.0.1:1421', reuseExistingServer: !process.env.CI },
});
