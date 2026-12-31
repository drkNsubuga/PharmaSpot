import { fileURLToPath } from 'node:url';
import { defineConfig, devices } from '@playwright/test';

/** Real screens, real Rust core, a new shop in memory for every test. */
export default defineConfig({
	testDir: 'tests',
	fullyParallel: true,
	workers: 4,
	timeout: 20_000,
	reporter: [['line']],
	use: { baseURL: 'http://127.0.0.1:4173', channel: 'chrome', locale: 'en-GB', timezoneId: 'Africa/Kampala' },
	projects: [
		{ name: 'laptop', use: { viewport: { width: 1366, height: 768 } } },
		{ name: 'phone', use: { ...devices['Pixel 7'], channel: 'chrome' }, testMatch: /layout|phone/ }
	],
	webServer: {
		command: `"${fileURLToPath(new URL('../../target/debug/pharmaspot-devserver', import.meta.url))}" build 4173`,
		url: 'http://127.0.0.1:4173',
		reuseExistingServer: false
	}
});
