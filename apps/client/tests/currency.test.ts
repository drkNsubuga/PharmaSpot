/** The code on the screen is always the one that was chosen. */
import { CURRENCIES, CURRENCY_OF, decimalsOf } from '../src/lib/currency.ts';
import { test, expect } from './till.ts';

test('every country has one official code', () => {
	const known = Intl.supportedValuesOf('currency');
	// XCG and ZWG are so new that an older computer may not know their names.
	expect(CURRENCIES.filter((c) => !/^[A-Z]{3}$/.test(c) || !(known.includes(c) || ['XCG', 'ZWG'].includes(c)))).toEqual([]);
	expect(Object.keys(CURRENCY_OF).length).toBeGreaterThan(200);
	expect(Object.keys(CURRENCY_OF).filter((c) => !/^[A-Z]{2}$/.test(c))).toEqual([]);
	const some = { UG: 'UGX', KE: 'KES', TZ: 'TZS', RW: 'RWF', SS: 'SSP', NG: 'NGN', GH: 'GHS', ZA: 'ZAR', IN: 'INR', FR: 'EUR', DE: 'EUR', US: 'USD', GB: 'GBP', SN: 'XOF', CM: 'XAF', KW: 'KWD' };
	for (const [land, code] of Object.entries(some)) expect(CURRENCY_OF[land], land).toBe(code);
	expect([decimalsOf('UGX'), decimalsOf('KES'), decimalsOf('KWD')]).toEqual([0, 2, 3]);
});

test('the currency follows the country at once, and stays the one that was chosen', async ({ till, page }) => {
	await till.open('/more/settings');
	await till.pin();
	const [country, currency] = [page.getByRole('combobox', { name: 'Country' }), page.getByRole('combobox', { name: 'Currency' })];
	await expect(currency).toHaveValue('UGX');
	for (const [land, code] of [['Kenya', 'KES'], ['Nigeria', 'NGN'], ['France', 'EUR'], ['Uganda', 'UGX'], ['South Sudan', 'SSP']]) {
		await country.selectOption({ label: land });
		await expect(currency, land).toHaveValue(code);
	}
	await expect(currency.locator('option:checked')).toHaveText('SSP, South Sudanese Pound');
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('Saved.');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(page.getByRole('main')).toContainText('SSP 1,000');
	await expect(page.locator('body')).not.toContainText('UGX');
});

test('the notes to count belong to the currency, not to the country', async ({ till, page }) => {
	await till.open('/more/settings');
	await till.pin();
	await page.getByRole('combobox', { name: 'Currency' }).selectOption('TZS'); // a shop in Uganda near the border
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('Saved.');
	await till.open('/more/cash');
	await expect(page.getByRole('main')).toContainText('TZS 10,000');
	await expect(page.getByRole('main')).not.toContainText('50,000'); // Tanzania has no such note
});

test('an amount never breaks over two lines, also beside a picture', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open();
	const [p] = await till.core('search', { query: 'paracetamol', limit: 1 });
	await till.core('owner_unlock', { pin: '2468' });
	const dot = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
	await till.core('save_product', { input: { ...p, units: [p.units[0], { ...p.units[1], price: 1_250_000 }], picture: dot } });
	await till.core('owner_lock');
	for (const width of [1366, 1120, 1024, 390]) {
		await page.setViewportSize({ width, height: 768 });
		await till.open();
		const tile = page.getByRole('list', { name: 'Sold most here' }).getByRole('button', { name: /Paracetamol/ });
		await expect(tile.locator('img')).toBeVisible();
		await expect(tile).toContainText('UGX 1,250,000');
		const wrong = await page.evaluate(() => {
			const out: string[] = [];
			const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
			for (let n; (n = walk.nextNode()); ) {
				const at = n.textContent!.search(/UGX\s[\d,]+/);
				if (at < 0 || !n.parentElement!.checkVisibility()) continue;
				const range = document.createRange();
				range.setStart(n, at);
				range.setEnd(n, at + /UGX\s[\d,]+/.exec(n.textContent!)![0].length);
				if (new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size > 1) out.push(n.textContent!);
			}
			for (const b of document.querySelectorAll('li button')) if (b.scrollWidth > b.clientWidth + 1) out.push(`too wide: ${b.textContent}`);
			return out;
		});
		expect(wrong, `at ${width}`).toEqual([]);
	}
});
