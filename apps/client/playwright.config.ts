import { fileURLToPath } from 'node:url';
import { defineConfig, devices } from '@playwright/test';

/** Another port than `npm run demo`, so tests can run while somebody looks at the demo. */
const address = 'http://127.0.0.1:4174';

/** Real screens, real Rust core, a new shop in memory for every test. */
export default defineConfig({
	testDir: 'tests',
	fullyParallel: true,
	workers: process.env.CI ? 4 : 3, // four browsers can fill the memory of a small laptop
	timeout: 20_000,
	reporter: [['line']],
	use: { baseURL: address, channel: 'chrome', locale: 'en-GB', timezoneId: 'Africa/Kampala' },
	projects: [
		{ name: 'laptop', use: { viewport: { width: 1366, height: 768 } } },
		{ name: 'phone', use: { ...devices['Pixel 7'], channel: 'chrome' }, testMatch: /layout|phone/ }
	],
	webServer: {
		command: `"${fileURLToPath(new URL('../../target/debug/pharmaspot-devserver', import.meta.url))}" ${process.env.WEB_BUILD ?? 'build'} 4174`,
		url: address,
		reuseExistingServer: false
	}
});
