// Drives the real Windows app: a first sale, a hard stop, and everything is still there.
// Usage: node scripts/desktop.mjs <path to pharmaspot2.exe> [screenshot.png>
import { chromium } from '../apps/client/node_modules/@playwright/test/index.mjs';
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import assert from 'node:assert/strict';

const exe = resolve(process.argv[2]);
const folder = mkdtempSync(join(tmpdir(), 'pharmaspot-desktop-'));
const port = 9341;

const env = { ...process.env, PHARMASPOT_FOLDER: folder };
async function open() {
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
	const recovery = (await page.getByTestId('recovery').innerText()).replace(/[^A-Z0-9-]/g, '');
	await press('I wrote it down');
	await page.getByLabel('Type the last 4 characters').fill(recovery.slice(-4));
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
	// A second folder gets its first copy at once. After a cash-up the next one follows by itself, before anybody switches off.
	const core = (name, args) => page.evaluate(([n, a]) => window.__TAURI_INTERNALS__.invoke('core', { name: n, args: a }), [name, args]);
	const stick = join(folder, 'stick');
	mkdirSync(stick);
	await core('owner_unlock', { pin: '2468' });
	await core('backup_second', { folder: stick });
	const copies = () => readdirSync(join(stick, 'PharmaSpot, Desktop Test Pharmacy')).filter((n) => n.endsWith('.db')).length;
	assert.equal(copies(), 1);
	await new Promise((r) => setTimeout(r, 1100)); // names go by the second
	await core('cash_send', { id: crypto.randomUUID(), counted: 1000, note: '' });
	for (let i = 0; i < 100 && copies() < 2; i++) await new Promise((r) => setTimeout(r, 100));
	assert.equal(copies(), 2, 'the copy went to the second folder by itself');
	await app.kill(); // as if the power went off

	app = await open();
	({ page } = app);
	await page.getByRole('link', { name: 'Receipts' }).click();
	await page.getByRole('button', { name: /T1-000001/ }).waitFor();
	assert.ok(readdirSync(join(folder, 'backups')).length >= 1);
	if (process.argv[3]) await page.screenshot({ path: process.argv[3] });
	// Starting it again must not make a second window: the new one ends, the first one stays.
	const second = spawn(exe, { env, stdio: 'ignore' });
	const code = await Promise.race([new Promise((done) => second.once('exit', done)), new Promise((done) => setTimeout(done, 20_000, 'still running'))]);
	if (code === 'still running') second.kill();
	assert.equal(code, 0, 'the second start ends by itself');
	await page.getByRole('button', { name: /T1-000001/ }).waitFor();
	// Nothing but our own commands may be reachable from the page, and only pages about PharmaSpot may open.
	const refused = (command, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then(() => 'allowed', () => 'refused'), [command, args]);
	assert.equal(await refused('plugin:app|version'), 'refused');
	assert.equal(await refused('open_page', { address: 'https://example.com/' }), 'refused');
	// The internet rule of the window: the list of versions, and nothing else.
	const reach = (address) => page.evaluate((a) => fetch(a).then(() => 'reached', () => 'blocked'), address);
	assert.equal(await reach('https://api.github.com/users/github'), 'blocked');
	if (process.env.CI) assert.equal(await reach('https://api.github.com/repositories/570070511/releases?per_page=50'), 'reached');
	console.log('ok  the desktop app sells, saves, survives a hard stop, opens only once, copies to a second folder, and refuses other commands');
} finally {
	await app.kill();
	rmSync(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
}
