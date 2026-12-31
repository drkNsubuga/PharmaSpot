// Drives the real Windows app: a first sale, a hard stop, and everything is still there.
// Usage: node scripts/desktop.mjs <path to pharmaspot2.exe> [screenshot.png>
import { chromium } from '../apps/client/node_modules/@playwright/test/index.mjs';
import { spawn } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const exe = resolve(process.argv[2]);
const folder = mkdtempSync(join(tmpdir(), 'pharmaspot-desktop-'));
const port = 9341;

async function open() {
	const env = { ...process.env, PHARMASPOT_FOLDER: folder };
	// WebView2 ignores these for administrators, which CI is. There, try-installer.sh sets a policy instead.
	if (!process.env.CI) Object.assign(env, { WEBVIEW2_USER_DATA_FOLDER: join(folder, 'webview'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` });
	const start = Date.now();
	const app = spawn(exe, { env, stdio: 'ignore' });
	let ended;
	const stopped = new Promise((done) => app.once('exit', (code) => done((ended = code ?? 'killed'))));
	// The first start on a new computer can be slow.
	while (Date.now() - start < 60_000 && ended === undefined) {
		const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null);
		const page = browser?.contexts()[0]?.pages()[0];
		if (page) {
			await page.locator('h1').first().waitFor({ state: 'attached' });
			page.setDefaultTimeout(10_000);
			console.log(`window ready after ${Date.now() - start} ms`);
			return { page, kill: async () => (app.kill('SIGKILL'), await stopped, await browser.close().catch(() => {}), await new Promise((r) => setTimeout(r, 1500))) };
		}
		await browser?.close();
		await new Promise((r) => setTimeout(r, 100));
	}
	app.kill();
	throw new Error(ended === undefined ? 'the window never appeared' : `the app closed by itself: ${ended}`);
}

let app = await open();
try {
	let { page } = app;
	const press = (name) => page.getByRole('button', { name }).click();
	await page.getByLabel('Shop name').fill('Desktop Test Pharmacy');
	await press('Continue');
	await page.getByLabel('4 digits', { exact: true }).fill('2468');
	await page.getByLabel('Once more').fill('2468');
	await press('Continue');
	await press('Add your first product');
	await page.getByLabel('Medicine name').fill('Paracetamol');
	await page.getByLabel('Strength', { exact: true }).fill('500 mg');
	await page.getByLabel('Price of one Tablet').fill('100');
	await page.getByLabel('Price of one Strip').fill('1000');
	await press('Save product');
	await page.getByRole('status').getByText('is saved').waitFor();
	await page.getByRole('link', { name: 'Sell', exact: true }).click();
	await press(/Paracetamol/);
	await press('Take payment');
	await press('Exact');
	await press('Complete sale');
	await page.getByText('Sale complete').waitFor();
	await page.getByRole('link', { name: 'More', exact: true }).click();
	await page.getByRole('link', { name: /Backups/ }).click();
	await press('Make a copy now');
	await page.getByText('made and checked').waitFor();
	await app.kill(); // as if the power went off

	app = await open();
	({ page } = app);
	await page.getByRole('link', { name: 'Receipts' }).click();
	await page.getByRole('button', { name: /T1-000001/ }).waitFor();
	assert.ok(readdirSync(join(folder, 'backups')).length >= 1);
	if (process.argv[3]) await page.screenshot({ path: process.argv[3] });
	// Nothing but our own command may be reachable from the page.
	const other = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('plugin:app|version').then(() => 'allowed', () => 'refused'));
	assert.equal(other, 'refused');
	console.log('ok  the desktop app sells, saves, survives a hard stop, and refuses other commands');
} finally {
	await app.kill();
	rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
