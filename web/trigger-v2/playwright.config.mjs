import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: 'tests/browser',
  fullyParallel: false,
  workers: 1,
  use: {
    baseURL: 'http://127.0.0.1:8325',
    viewport: { width: 1280, height: 820 },
    launchOptions: {
      executablePath: process.env.TRIGGER_CHROME ?? '/usr/bin/google-chrome',
    },
  },
  webServer: {
    command: 'npm run dev -- --port 8325 --strictPort',
    url: 'http://127.0.0.1:8325',
    reuseExistingServer: false,
  },
});
