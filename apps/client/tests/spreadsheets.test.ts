/** An owner with a list in Excel. Nobody types 2,000 products by hand, and no wrong price may slip in. */
import AxeBuilder from '@axe-core/playwright';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect, type Till } from './till.ts';

const EXCEL = fileURLToPath(new URL('../../../crates/core/tests/fixtures/excel.xlsx', import.meta.url));
const csv = (text: string) => ({ name: 'my list.csv', mimeType: 'text/csv', buffer: Buffer.from(text) });
const choose = (page: Page, file: string | ReturnType<typeof csv> | { name: string; mimeType: string; buffer: Buffer }) => page.locator('input[type=file]').setInputFiles(file);
const accessible = async (page: Page) => {
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
	expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`)).toEqual([]);
};
/** In any language. */
async function pin(page: Page) {
	const box = page.locator('dialog[open] input');
	await expect(box).toBeVisible();
	await box.pressSequentially('2468');
}
/** The button, not the hidden box for files behind it. */
const start = (page: Page) => page.locator('button', { hasText: 'Choose a file' });
/** A file that the page saves. */
async function saved(till: Till, page: Page, button: string) {
	const waiting = page.waitForEvent('download');
	await till.press(button);
	const file = await waiting;
	return { name: file.suggestedFilename(), content: await readFile((await file.path())!) };
}

test('a list from Excel comes in after a look, and only once', async ({ till, page }) => {
	await till.open('/more');
	await till.click(page.getByRole('link', { name: /Spreadsheets/ }));
	const main = page.getByRole('main');
	await choose(page, EXCEL);
	await till.pin();
	// One column is not known, so the page asks.
	await expect(main).toContainText('from row');
	await expect(page.getByLabel(/What is in .Selling price/)).toHaveValue('price');
	await expect(page.getByLabel(/What is in .Our remarks/)).toHaveValue('');
	await accessible(page);
	await till.press('Look at the products');

	await expect(main).toContainText('2 new products');
	await expect(main, 'the shop has it at another price').toContainText('1 product is already in your shop');
	await expect(main).toContainText('1 row stays out');
	const row = main.getByRole('listitem').filter({ hasText: 'Amoxicillin' });
	await expect(row).toContainText('made a date of a text');
	await expect(row).toContainText('#DIV/0!');
	await expect(main).toContainText('Hydrocortisone 1%');
	await expect(main).toContainText('0012345678905');
	await expect(main).toContainText('11/2027');
	expect(await till.core('search', { query: 'hydrocortisone', limit: 5 }), 'nothing is saved yet').toHaveLength(1);
	await accessible(page);
	await till.press('Bring in 2 products');
	await expect(till.cart()).toContainText('The products are in your shop');
	await accessible(page);

	await till.press('Choose another file');
	await choose(page, EXCEL);
	await till.press('Look at the products');
	await expect(main).toContainText('3 products are already in your shop');
	await expect(till.button(/^Bring in/)).toBeDisabled();
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	expect((await till.core('search', { query: 'paracetamol', limit: 1 }))[0].units[0].price, 'as before').toBe(100);
	await expect(till.total(), 'nobody scans before the page is there').toBeVisible();
	await till.scan('0012345678905');
	await expect(till.total()).toContainText('6,000');
});

test('the person says what an unknown column is', async ({ till, page }) => {
	await till.open('/more/spreadsheets');
	await choose(page, csv('Dawa;Kiasi;Tsh;Pakiti;\nZinki;20 mg;1.500;x;\nChuma;;250;x;hello'));
	await till.pin();
	await expect(page.getByRole('main')).toContainText('Two columns are always needed');
	await expect(till.button('Look at the products')).toBeDisabled();
	await page.getByLabel(/What is in .Dawa/).selectOption({ label: 'Medicine name' });
	await page.getByLabel(/What is in .Kiasi/).selectOption({ label: 'Price of a single unit' });
	await page.getByLabel(/What is in .Tsh/).selectOption({ label: 'Price of a single unit' });
	await expect(page.getByLabel(/What is in .Kiasi/), 'one meaning, one column').toHaveValue('');
	await expect(page.getByLabel('What is in Column E, without a name?')).toBeVisible();
	await till.press('Look at the products');
	const main = page.getByRole('main');
	await expect(main).toContainText('can mean two different amounts');
	await expect(main).toContainText('1 new product');
	await till.press('Change the columns');
	await expect(page.getByLabel(/What is in .Tsh/)).toHaveValue('price');
	await choose(page, { name: 'old.xls', mimeType: 'application/vnd.ms-excel', buffer: Buffer.from('d0cf11e0a1b11ae1', 'hex') });
	await expect(main).toContainText('from an old Excel, or it has a password');
	await choose(page, { name: 'large.xlsx', mimeType: 'application/zip', buffer: Buffer.alloc(10 * 1024 * 1024 + 1) });
	await expect(main).toContainText('too large');
	await expect(start(page), 'back at the start').toBeEnabled();
});

test('the data goes out, and products come back in every language', async ({ till, page }) => {
	const [soap] = await till.core('search', { query: 'hydrocortisone', limit: 1 });
	await till.core('owner_unlock', { pin: '2468' });
	await till.core('products_vat', { ids: [soap.id], vat: true });
	await till.core('owner_lock');
	await till.open('/more/spreadsheets', 'fr');
	const waiting = page.waitForEvent('download');
	await till.press('Produits et prix');
	await pin(page);
	const file = await waiting;
	expect(file.suggestedFilename()).toBe('PharmaSpot Produits et prix 2026-12-30.xlsx');
	const content = await readFile((await file.path())!);
	await expect(page.getByRole('status')).toContainText('Le fichier est enregistré');

	// Another shop, in Arabic, understands the French file without a question.
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.core('setup', { input: { name: 'B', country: 'SD', currency: 'UGX', decimals: 0, language: 'ar', time_zone: 'Africa/Khartoum', pin: '2468' } });
	await till.open('/more/spreadsheets', 'ar');
	await choose(page, { name: 'x.xlsx', mimeType: 'application/zip', buffer: content });
	await pin(page);
	await expect(page.getByRole('main')).toContainText('منتجات جديدة: 12');
	await expect(page.getByRole('main'), 'one of them has VAT').toContainText('خاضع');
	await till.press('أدخل المنتجات (12)');
	await expect(till.cart()).toContainText('المنتجات الآن في صيدليتك');
	const [metformin] = await till.core('search', { query: 'metformin', limit: 1 });
	expect(metformin.units).toEqual([{ name: 'Tablet', size: 1, price: 250 }, { name: 'Strip', size: 14, price: 3500 }]);
	expect(metformin.form).toBe('tablet');
});

test('sales of chosen days, stock and the template', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open('/more/spreadsheets');
	await till.press('Choose days');
	await expect(till.button('Sales and refunds')).toBeDisabled();
	await page.getByLabel('First day').fill('2026-12-29');
	await page.getByLabel('Last day').fill('2026-12-28');
	await till.press('Sales and refunds');
	await till.pin();
	await expect(page.getByRole('alert')).toContainText('a last day that is not before it');
	await page.getByLabel('Last day').fill('2026-12-29');
	await accessible(page);
	expect((await saved(till, page, 'Sales and refunds')).name).toBe('PharmaSpot Sales and refunds 2026-12-29 2026-12-29.xlsx');
	expect((await saved(till, page, 'Stock by batch')).content.subarray(0, 2).toString()).toBe('PK');
	const template = await saved(till, page, 'Get an empty template');
	expect(template.name).toBe('PharmaSpot template.xlsx');
	await choose(page, { name: template.name, mimeType: 'application/zip', buffer: template.content });
	await expect(page.getByRole('main'), 'the examples never come in').toContainText('There are no products in this file');
});

test('without the PIN nothing goes in or out', async ({ till, page }) => {
	await till.open('/more/spreadsheets');
	await till.press('Stock by batch');
	await expect(page.getByLabel('Owner PIN, 4 digits')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(page.getByRole('status')).toHaveCount(0);
	await choose(page, EXCEL);
	await page.getByLabel('Owner PIN, 4 digits').waitFor();
	await page.keyboard.press('Escape');
	await expect(start(page)).toBeEnabled();
});

test('the preview fits a phone', async ({ till, page }) => {
	await page.setViewportSize({ width: 360, height: 740 });
	const wide = () => page.evaluate(() => Math.max(...[document.documentElement, ...document.querySelectorAll('main')].map((e) => e.scrollWidth - e.clientWidth)));
	await till.open('/more/spreadsheets', 'fr');
	await page.locator('input[type=file]').setInputFiles(EXCEL);
	await pin(page);
	await expect(page.locator('select').first()).toBeVisible();
	expect(await wide()).toBeLessThanOrEqual(0);
	await page.getByRole('button', { name: 'Voir les produits' }).click();
	await expect(page.getByRole('main')).toContainText('Hydrocortisone');
	expect(await wide()).toBeLessThanOrEqual(0);
});
