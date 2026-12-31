/** The version, the help pages, and what is told to the outside world: nothing about the shop. */
import type { Page, Request } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { newest } from '../src/lib/versions.ts';
import { test, expect } from './till.ts';

/** Read from the project, so these tests stay right after every release. */
const MINE: string = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')).version;
const NEWER = '9.9.9';

/** Answers for GitHub and remembers what it was asked. */
async function github(page: Page, tags: string[] | null): Promise<Request[]> {
	const asked: Request[] = [];
	await page.route('https://api.github.com/**', (route) => {
		asked.push(route.request());
		return tags ? route.fulfill({ json: tags.map((tag_name) => ({ tag_name })), headers: { 'access-control-allow-origin': '*' } }) : route.abort();
	});
	return asked;
}

test('the right version is offered', () => {
	const all = ['v1.9.0', 'v2.0.0-alpha.2', 'v2.0.0-alpha.10', 'v2.0.0-beta.1', 'v2.0.0', 'v2.1.0-alpha.1', 'nonsense', 'v2.x', 'v9.9.9-evil.1'];
	expect(newest('v2.0.0-alpha.1', all.slice(0, 3)), '10 is more than 2').toBe('v2.0.0-alpha.10');
	expect(newest('v2.0.0-alpha.1', all.slice(0, 5)), 'finished comes after previews').toBe('v2.0.0');
	expect(newest('v2.0.0', all), 'no previews for a shop that has none').toBe('v2.0.0');
	expect(newest('v2.0.0', [...all, 'v2.0.1'])).toBe('v2.0.1');
	expect(newest('v2.3.0', all), 'never an older one').toBe('v2.3.0');
	expect(newest('v2.0.0', ['v1.10.0']), '1.x is another app').toBe('v2.0.0');
});

test('a new version is announced where the owner looks, and not in the way of selling', async ({ till, page }) => {
	const asked = await github(page, ['v1.6.0', `v${NEWER}`]);
	await till.open('/more/help');
	await expect(page.getByRole('main')).toContainText(new RegExp(`You have PharmaSpot .?${MINE.replaceAll('.', '\\.')}`));
	expect(asked, 'a page never asks by itself').toHaveLength(0);
	await till.press('Look now');
	const news = page.getByRole('link', { name: 'See what is new' });
	await expect(news).toHaveAttribute('href', `https://github.com/drkNsubuga/PharmaSpot/releases/tag/v${NEWER}`);

	expect(asked).toHaveLength(1);
	expect(asked[0].url()).toBe('https://api.github.com/repositories/570070511/releases?per_page=50');
	expect(asked[0].method()).toBe('GET');
	expect(asked[0].postData()).toBeNull();
	expect(Object.keys(await asked[0].allHeaders()).filter((h) => /referer|cookie|shop|authorization/.test(h))).toEqual([]);

	await till.click(page.getByRole('link', { name: 'More', exact: false }).first());
	await expect(page.getByRole('main')).toContainText(new RegExp(`PharmaSpot .?${NEWER.replaceAll('.', '\\.')}.? is ready`));
	await page.reload();
	await expect(page.getByRole('navigation'), 'remembered without internet').toContainText('is ready');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(page.getByRole('main')).not.toContainText('is ready');
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await till.pin();
	await expect(page.getByRole('main')).toContainText('is ready');
});

test('without internet nothing is lost, and the newest version says so', async ({ till, page }) => {
	till.expected.push('ERR_FAILED');
	await github(page, null);
	await till.open('/more/help');
	await till.press('Look now');
	await expect(page.getByRole('main')).toContainText('Check the internet connection');
	await page.unroute('https://api.github.com/**');
	await github(page, ['v1.6.0']);
	await till.press('Look now');
	await expect(page.getByRole('main')).toContainText('This is the newest version');
});

test('the installed app looks once a day, unless the shop says no, and opens pages in the browser', async ({ till, page }) => {
	// The page thinks it runs in Tauri. Its commands go to the same test server.
	await page.addInitScript((shop) => {
		const opened: string[] = [];
		Object.assign(window, {
			opened,
			__TAURI_INTERNALS__: {
				async invoke(command: string, args: { address: string }) {
					if (command === 'open_page') return void opened.push(args.address);
					const reply = await fetch('/call', { method: 'POST', headers: { 'x-shop': shop }, body: JSON.stringify(args) });
					const body = await reply.json();
					if (!reply.ok) throw body;
					return body;
				}
			}
		});
	}, till.shop);
	const asked = await github(page, [`v${NEWER}`]);
	const back = () => page.evaluate(() => window.dispatchEvent(new Event('focus')));
	await till.open('/more/help');
	await till.click(page.getByRole('group', { name: 'Look for new versions' }).getByRole('button', { name: 'Off' }));
	await back();
	await page.waitForTimeout(300);
	expect(asked, 'switched off').toHaveLength(0);
	await till.click(page.getByRole('group', { name: 'Look for new versions' }).getByRole('button', { name: 'On' }));
	await back();
	await expect(page.getByRole('link', { name: 'See what is new' })).toBeVisible();
	await back();
	await page.waitForTimeout(300);
	expect(asked, 'once a day').toHaveLength(1);

	await till.click(page.getByRole('link', { name: 'Read the manual' }));
	await till.click(page.getByRole('link', { name: 'Report a mistake' }));
	await expect.poll(() => page.evaluate(() => (window as unknown as { opened: string[] }).opened.length)).toBe(2);
	const [manual, report] = await page.evaluate(() => (window as unknown as { opened: string[] }).opened);
	expect(manual).toBe('https://drknsubuga.github.io/PharmaSpot/');
	expect(['Windows', 'Mac', 'Linux'].map((system) => `https://github.com/drkNsubuga/PharmaSpot/issues/new?template=bug.yml&version=${MINE}&system=${system}`)).toContain(report);
	expect(page.context().pages(), 'nothing opens inside the app').toHaveLength(1);
});
