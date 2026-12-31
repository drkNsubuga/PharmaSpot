/** From a new installation to selling with everything from a real 1.6 backup. */
import AxeBuilder from '@axe-core/playwright';
import { fileURLToPath } from 'node:url';
import { test, expect, PIN } from './till.ts';

const BACKUP = fileURLToPath(new URL('../../../crates/core/tests/fixtures/v1-backup.zip', import.meta.url));

test('a shop moves over from 1.x and sells at once', async ({ till, page }) => {
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.open();
	await page.getByLabel('Shop name').fill('Sunrise Pharmacy');
	await till.press('Continue');
	await page.getByLabel('4 digits', { exact: true }).fill(PIN);
	await page.getByLabel('Once more').fill(PIN);
	await till.press('Continue');
	await till.codeOnPaper();
	await till.press('Move from PharmaSpot 1.x');

	const choose = page.getByLabel('Choose the backup file');
	await choose.setInputFiles({ name: 'holiday.zip', mimeType: 'application/zip', buffer: Buffer.from('not a backup') });
	await expect(page.getByRole('main')).toContainText('not a complete PharmaSpot 1.x backup');
	await choose.setInputFiles(BACKUP);
	const main = page.getByRole('main');
	await expect(main).toContainText('Sunrise & Sons Pharmacy');
	await expect(main).toContainText('191,950');
	await expect(main).toContainText('1 order was never paid');
	await expect(main).toContainText('Old Cough Syrup');
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag22aa']).analyze();
	expect(violations.map((v) => v.id)).toEqual([]);

	await till.press('Bring everything over');
	await till.pin();
	await expect(till.cart()).toContainText('Everything is here');
	await till.click(till.cart().getByRole('link', { name: 'Go to Sell' }));
	await expect(page.getByRole('list', { name: 'Sold most here' }).getByRole('button').first()).toContainText('Paracetamol 500mg');
	await expect(page.getByRole('list', { name: 'Sold most here' }).getByRole('button').first().locator('img'), 'with its old picture').toBeVisible();
	await till.scan('12345678905'); // without the zeros the box has
	await expect(till.total()).toContainText('1,000');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('T1-000001');
});

test('some products of a shelf can be counted now and the rest later', async ({ till, page }) => {
	await till.open('/stock/count');
	await till.press(/C3/);
	await page.getByLabel(/^Full packs of .Metformin/).fill('100');
	await expect(till.cart()).toContainText('1 is not counted');
	await till.press('Finish and compare');
	await till.press('Not sure');
	await till.press('Correct the stock');
	await till.pin();
	await expect(till.cart()).toContainText('Stock corrected');
	expect(await till.stock('metformin')).toBe(100 * 14);
	expect(await till.stock('metronidazole'), 'not counted, so not changed').toBe(700);
});
