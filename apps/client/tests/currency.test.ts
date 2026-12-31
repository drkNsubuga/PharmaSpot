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
