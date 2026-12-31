/** VAT: off until the owner wants it, inside the price, and right on paper. */
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Till } from './till.ts';

/** VAT at 18% on rehydration salts and salbutamol, set without the screens. Invented: it says nothing about real products. */
async function withVat(till: Till, rate = 1800) {
	const { shop } = await till.core('status');
	await till.core('owner_unlock', { pin: '2468' });
	await till.core('save_shop', { shop: { ...shop, vat_rate: rate, tax_number: 'TIN 1000123456' } });
	const ids = await Promise.all(['oral', 'salbutamol'].map(async (query) => (await till.core('search', { query, limit: 1 }))[0].id));
	expect(await till.core('products_vat', { ids, vat: true })).toBe(2);
	await till.core('owner_lock');
}
const paper = (till: Till) => till.page.getByRole('region', { name: 'Receipt' });

test('a shop without VAT sees nothing of it', async ({ till, page }) => {
	await page.addInitScript(() => (window.print = () => {}));
	await till.open();
	await till.press(/Oral rehydration/);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.press('Print receipt');
	await page.emulateMedia({ media: 'print' });
	await expect(paper(till)).toContainText('T1-000001');
	await expect(paper(till)).not.toContainText('VAT');
	await page.emulateMedia({ media: 'screen' });
	for (const path of ['/stock', '/stock/product', '/more', '/reports', '/more/receipt']) {
		await till.open(path);
		if (path === '/reports') await till.pin();
		await page.waitForTimeout(300);
		await expect(page.locator('body'), path).not.toContainText(/VAT|Exempt/);
	}
});

test('the owner turns VAT on and marks many products at once', async ({ till, page }) => {
	await till.open('/more/settings');
	await till.pin();
	const main = page.getByRole('main');
	await till.click(main.getByRole('group', { name: 'VAT' }).getByRole('button', { name: 'On' }));
	await expect(till.button('Save'), 'no rate is made up').toBeDisabled();
	const rate = page.getByLabel('Standard VAT rate');
	await expect(rate).toHaveValue('');
	for (const wrong of ['0', '51', '180', '16.555', 'abc']) {
		await rate.fill(wrong);
		await expect(main).toContainText('This rate is not possible');
		await expect(till.button('Save')).toBeDisabled();
	}
	await rate.fill('16,5');
	await till.press('Save');
	await expect(main).toContainText('VAT is on. Only products that you mark have VAT');
	await expect(main).toContainText('Your receipts have no tax number yet');
	expect((await till.core('status')).shop.vat_rate).toBe(1650);
	await till.press('Choose the products');

	const list = page.getByRole('list', { name: 'Products' });
	await expect(list.getByRole('checkbox')).toHaveCount(12);
	await expect(till.button('Exempt 12'), 'everything starts as exempt').toBeVisible();
	await expect(till.button('With VAT')).toBeDisabled();
	const search = page.getByLabel('Search by name');
	await search.fill('amox');
	await expect(list.getByRole('checkbox')).toHaveCount(2);
	await till.press('Tick all 2');
	await search.fill('oral');
	await expect(list.getByRole('checkbox')).toHaveCount(1);
	await list.getByRole('checkbox', { name: /Oral rehydration/ }).check();
	await expect(main, 'ticks stay while searching').toContainText('3 ticked');
	await till.press('With VAT');
	await expect(main).toContainText('Saved as “With VAT”: 3');
	await expect(main).toContainText('0 ticked');
	await search.fill('');
	await till.press('With VAT 3');
	await expect(list.getByRole('checkbox')).toHaveCount(3);
	await list.getByRole('checkbox', { name: /Oral rehydration/ }).check();
	await till.press('Exempt');
	await expect(list.getByRole('checkbox')).toHaveCount(2);

	// Off again: nothing is left of it, and the products keep their mark for later.
	await till.open('/more/settings');
	await till.pin().catch(() => {});
	await till.click(main.getByRole('group', { name: 'VAT' }).getByRole('button', { name: 'Off' }));
	await till.press('Save');
	await expect(main).toContainText('Saved.');
	expect((await till.core('status')).shop.vat_rate).toBe(0);
	await till.open('/more/vat');
	await expect(main).toContainText('VAT is off for this shop');
});

test('the receipt marks the lines with VAT and adds up, also on narrow paper and in Arabic', async ({ till, page }) => {
	await page.addInitScript(() => (window.print = () => {}));
	await till.open();
	await withVat(till);
	const { shop } = await till.core('status');
	await till.core('owner_unlock', { pin: '2468' });
	await till.core('save_shop', { shop: { ...shop, receipt: { ...shop.receipt, paper: '58', large_text: true } } });
	await page.reload();
	await till.press(/Oral rehydration/);
	await till.press(/Salbutamol/);
	await till.press(/Paracetamol/);
	await expect(till.total(), 'the customer pays the same').toContainText('19,800');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.press('Print receipt');
	await page.emulateMedia({ media: 'print' });
	const p = paper(till);
	await expect(p.getByRole('listitem').filter({ hasText: 'Oral' })).toContainText('*');
	await expect(p.getByRole('listitem').filter({ hasText: 'Salbutamol' })).toContainText('*');
	await expect(p.getByRole('listitem').filter({ hasText: 'Paracetamol' })).not.toContainText('*');
	await expect(p).toContainText('TIN 1000123456');
	await expect(p).toContainText(/\* VAT .?18%.*2,868/); // 122.03 + 2,745.76
	await expect(p).toContainText(/Total without VAT.*16,932/);
	const fits = () => p.evaluate((e) => [...e.querySelectorAll('p, li, span')].filter((x) => x.getBoundingClientRect().right > e.firstElementChild!.getBoundingClientRect().right + 1 || x.getBoundingClientRect().left < e.firstElementChild!.getBoundingClientRect().left - 1).length);
	expect(await fits()).toBe(0);
	await page.emulateMedia({ media: 'screen' });

	// Something with VAT comes back, and the paper says how much of that was VAT.
	const [sale] = await till.core('receipts', { query: '' });
	const line = sale.lines.find((l: { name: string }) => l.name.startsWith('Oral'));
	await till.core('owner_unlock', { pin: '2468' });
	await till.core('refund', { input: { sale_id: sale.id, reason: 'wrong_item', to_shelf: true, lines: [{ line_id: line.id, qty: 1 }] } });
	await page.goto(`/refund?find=${sale.number}&shop=${till.shop}&lang=ar`);
	await till.press('طباعة الإيصال');
	await page.emulateMedia({ media: 'print' });
	const arabic = page.locator('section.paper');
	await expect(arabic).toContainText(/\* ضريبة القيمة المضافة .?18%.*2,868/);
	await expect(arabic).toContainText('30/12/2026');
	await expect(arabic).toContainText(/الإجمالي بدون الضريبة.*16,932/);
	await expect(arabic).toContainText(/الضريبة في المبلغ المردود.*122/);
	expect(await arabic.evaluate((e) => [...e.querySelectorAll('p, li, span')].filter((x) => x.scrollWidth > x.clientWidth + 1 && getComputedStyle(x).display !== 'inline').length)).toBe(0);
});

test('the owner sees the VAT of the day, and it is not profit', async ({ till, page }) => {
	await till.open();
	await withVat(till);
	const [p] = await till.core('search', { query: 'salbutamol', limit: 1 });
	const sale = { id: crypto.randomUUID(), cart: { lines: [{ product_id: p.id, unit: 0, qty: 1 }], percent: 0, amount: 0 }, pay: { method: 'card', given: 0, reference: '' } };
	await till.core('sale_complete', sale);
	await till.open('/reports');
	await till.pin();
	const main = page.getByRole('main');
	await expect(main).toContainText(/VAT, not part of the profit.{0,3}UGX.2,746/);
	await expect(main).toContainText(/Profit, 10% of sales.{0,3}UGX.1,754/); // 18,000 − 2,746 − 13,500
});

test('staff cannot decide about VAT', async ({ till, page }) => {
	await till.open();
	await withVat(till);
	await till.open('/more/vat');
	await expect(page.getByRole('dialog')).toContainText('VAT is for the owner');
	await till.open('/stock/product');
	await page.getByLabel('Medicine name').fill('Hand cream');
	await page.getByLabel('Price of one Tablet').fill('5000');
	const vat = page.getByRole('group', { name: 'VAT' });
	await expect(vat.getByRole('button', { name: 'Exempt', pressed: true })).toBeVisible();
	await till.click(vat.getByRole('button', { name: 'With VAT' }));
	await till.press('Save product');
	await expect(page.getByRole('dialog')).toContainText('VAT is for the owner');
	expect(await till.core('search', { query: 'hand cream', limit: 1 })).toEqual([]);
	await till.pin();
	await expect(till.message()).toContainText('is saved');
	expect((await till.core('search', { query: 'hand cream', limit: 1 }))[0].vat).toBe(true);
	await till.open('/stock');
	await till.press(/Hand cream/);
	await expect(page.getByRole('complementary')).toContainText('With VAT');
});

for (const lang of ['en', 'x-long', 'ar'])
	test(`the pages of a shop with VAT fit and are accessible in ${lang}`, async ({ till, page }) => {
		test.slow();
		await till.open();
		await withVat(till);
		for (const width of [412, 1366])
			for (const path of ['/more/vat', '/more/settings', '/more/receipt', '/reports', '/stock/product']) {
				await page.setViewportSize({ width, height: 800 });
				await till.core('owner_unlock', { pin: '2468' });
				await till.open(path, lang);
				await expect(page.locator('main h1')).toBeVisible();
				await page.waitForTimeout(300);
				if (path === '/more/vat') await page.getByRole('checkbox').first().check();
				expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), `${path} at ${width}`).toBeLessThanOrEqual(0);
				if (lang !== 'en') continue;
				const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
				expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`), `${path} at ${width}`).toEqual([]);
			}
	});
