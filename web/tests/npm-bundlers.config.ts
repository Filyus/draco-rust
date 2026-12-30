import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: '.',
  testMatch: 'npm-bundlers.spec.ts',
  reporter: 'list',
  workers: 1,
  timeout: 180_000,
});
