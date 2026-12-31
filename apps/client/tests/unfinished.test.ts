/** Things that must not get lost or go wrong while a pharmacy is busy: unfinished work, wrong labels, a forgotten PIN. */
import { test, expect } from './till.ts';

test('a half-counted delivery waits while a customer is served', async ({ till, page }) => {
	await till.open('/receive');
	await page.getByLabel('Supplier').fill('Medical Stores');
	await till.scan('8901007');
	await expect(page.getByLabel(/Batch of/), 'the cursor is there first').toBeFocused();
	await page.getByLabel(/Batch of/).fill('M91');
	await page.getByLabel(/Expiry of/).fill('0427');
	// A new line leaves the boxes of the other lines alone.
	const before = await page.getByLabel(/Quantity of .*Metformin/).elementHandle();
	await till.scan('8901011');
	await expect(page.getByLabel(/Batch of .*Paracetamol/), 'the scan moves the cursor to the new line').toBeFocused();
	expect(await before!.evaluate((box) => box.isConnected)).toBe(true);
	await page.getByLabel(/Quantity of .*Metformin/).fill('10');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(/Artemether/);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');

	await page.reload(); // even when the power goes off
	await till.click(page.getByRole('link', { name: 'Deliveries', exact: true }));
	await expect(page.getByRole('main')).toContainText('You can go on where you stopped');
	await expect(page.getByLabel('Supplier')).toHaveValue('Medical Stores');
	await expect(page.getByLabel(/Quantity of .*Metformin/)).toHaveValue('10');
	await expect(page.getByLabel(/Expiry of .*Metformin/)).toHaveValue('04/2027');
	await page.getByLabel(/Batch of .*Paracetamol/).fill('P70');
	await page.getByLabel(/Expiry of .*Paracetamol/).fill('09/2028');
	await page.getByLabel(/Quantity of .*Paracetamol/).fill('5');
	await till.press('Send for approval');
	await expect(page.getByRole('complementary')).toContainText('Medical Stores');
	await expect(page.getByLabel('Supplier'), 'sent, so the next one starts empty').toHaveValue('');
	await page.reload();
	await expect(page.getByRole('main')).not.toContainText('You can go on where you stopped');
});

test('a sale in the middle of a shelf count is not a mistake', async ({ till, page }) => {
	await till.open('/stock/count');
	await till.press(/^.?A2.?$/);
	await page.getByLabel(/^Full packs of .*Paracetamol/).fill('340');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(/Paracetamol/);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.open('/stock/count');
	await expect(page.getByLabel(/^Full packs of .*Paracetamol/)).toHaveValue('340');
	await till.press('Finish and compare');
	await expect(page.getByRole('complementary')).toContainText(/Different\s*0/);
	await till.press('Correct the stock');
	await till.pin();
	await expect(page.getByRole('complementary')).toContainText('is right');
	expect(await till.stock('paracetamol')).toBe(3390);
	await till.open('/stock/count?shelf=A2');
	await expect(page.getByLabel(/^Full packs of .*Paracetamol/), 'finished').toHaveValue('');
});

test('a new product waits too, and can be started again', async ({ till, page }) => {
	await till.open('/stock/product');
	await page.getByLabel('Medicine name').fill('Ciprofloxacin');
	await page.getByLabel('Price of one Tablet').fill('300');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.open('/stock/product');
	await expect(page.getByLabel('Medicine name')).toHaveValue('Ciprofloxacin');
	await till.open('/stock/product?code=555000111');
	await expect(page.getByLabel('Medicine name'), 'another box was scanned').toHaveValue('');
	await expect(page.getByLabel(/^Barcode/)).toHaveValue('555000111');
	await page.getByLabel('Medicine name').fill('Zinc');
	await till.open('/stock/product');
	await till.press('Start again');
	await expect(page.getByLabel('Medicine name')).toHaveValue('');
	await page.reload();
	await expect(page.getByRole('main')).not.toContainText('You can go on where you stopped');
});

test('the owner corrects an expiry date, and the medicine is blocked at once', async ({ till, page }) => {
	await till.open('/stock');
	await till.press(/Metformin/);
	const side = page.getByRole('complementary');
	await expect(side.getByRole('heading', { level: 2 })).toContainText('Metformin');
	await till.click(side.getByRole('button', { name: /Correct batch .*M40/ }));
	await side.getByLabel('Expires').fill('1327');
	await side.getByLabel('Expires').blur();
	await expect(side).toContainText('not a month and year');
	await side.getByLabel('Batch', { exact: true }).fill('m41');
	await side.getByLabel('Expires').fill('1126');
	await till.click(side.getByRole('button', { name: 'Save' }));
	await till.pin();
	await expect(side).toContainText('M41');
	await expect(side).toContainText('11/2026');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(/Metformin/);
	await expect(page.getByRole('main')).toContainText('cannot be sold');
	await expect(till.cart()).not.toContainText('Metformin');
});

test('a product is no longer sold, and comes back', async ({ till, page }) => {
	await till.open('/stock');
	const side = page.getByRole('complementary');
	const main = page.getByRole('main');
	await till.press(/Ibuprofen/);
	await expect(side.getByRole('heading', { level: 2 })).toContainText('Ibuprofen');
	await till.press('Stop selling…');
	await till.press('Stop selling');
	await till.pin();
	await expect(main).toContainText('There is still stock of');
	await till.press(/Omeprazole/); // the count says 0
	await expect(side.getByRole('heading', { level: 2 })).toContainText('Omeprazole');
	await till.press('Stop selling…');
	await till.press('Stop selling');
	await expect(main).toContainText('is no longer sold');
	await expect(main.getByRole('button', { name: /^.?Omeprazole/ })).toHaveCount(0);
	expect(await till.core('search', { query: 'omeprazole', limit: 5 })).toEqual([]);
	await till.press('No longer sold 1');
	await expect(side).toContainText('Omeprazole');
	await till.press('Sell it again');
	await expect(main).toContainText('is sold again');
	expect(await till.core('search', { query: 'omeprazole', limit: 5 })).toHaveLength(1);
});

test('wrong PINs make everybody wait, and the owner can make a new code', async ({ till, page }) => {
	await till.open('/more/settings');
	const box = page.getByLabel('Owner PIN, 4 digits');
	for (let i = 0; i < 5; i++) {
		await box.pressSequentially('9999');
		await expect(page.getByRole('dialog').getByRole('alert')).toContainText(i < 4 ? `Tries left: \u2066${4 - i}` : 'Wait \u20661\u2069 min');
	}
	await expect(box).toBeDisabled();
	await till.press('Forgot the PIN?');
	await expect(page.getByLabel('Recovery code')).toBeVisible();
	await till.press('Back');
	await till.press('Back');

	const other = `code-${till.shop}`;
	(till as { shop: string }).shop = `demo-${other}`;
	await till.open('/more/settings');
	await till.pin();
	await till.press('Make a new code');
	const code = await till.codeOnPaper();
	await expect(page.getByRole('main')).toContainText('Your new recovery code works from now on');
	await till.core('owner_lock');
	expect(await till.core('owner_recover', { code, pin: '7391' })).toMatch(/^\w{4}-\w{4}-\w{4}$/);
});

test('editing keeps a box without a strip, and the name of the pack', async ({ till, page }) => {
	const units = [{ name: 'Tube 15 g', size: 1, price: 6000 }, { name: 'Box', size: 12, price: 60000 }];
	const input = { id: null, name: 'Clotrimazole', strength: '1%', form: 'cream', brand: '', shelf: 'D4', low: 5, zero_rule: 'warn', units, barcodes: ['777000111', '777000222'] };
	await till.open('/stock');
	const { id } = await till.core('save_product', { input });
	await till.open(`/stock/product?id=${id}`);
	await expect(page.getByLabel('Price of one Box')).toHaveValue('60,000');
	await page.getByLabel('Shelf').fill('D5');
	await till.press('Save product');
	await till.pin();
	await expect(page).toHaveURL(/\/stock\?id/);
	const after = await till.core('product', { id });
	expect(after.units).toEqual(units);
	expect(after.barcodes.toSorted()).toEqual(['777000111', '777000222']);
	expect([after.shelf, after.low]).toEqual(['D5', 5]);
});

test('expired packs on the shelf are said, and the history has months', async ({ till, page }) => {
	await till.open('/stock');
	const row = page.getByRole('row').filter({ hasText: 'Hydrocortisone' });
	await expect(row).toContainText(/\b0 × .?tube 15 g.* to sell/);
	await expect(row).toContainText(/11 × .?tube 15 g.* expired/);
	await expect(page.getByRole('row').filter({ hasText: 'Metformin' })).not.toContainText('to sell');
	await till.press(/Metformin/);
	await expect(page.getByRole('complementary')).toContainText('20 Nov');
});

test('daily work stands before settings', async ({ till, page }) => {
	await till.open('/more');
	const links = (group: string) => page.getByRole('region', { name: group }).getByRole('link');
	await expect(links('Every day')).toHaveCount(5);
	await expect(links('Every day').nth(1)).toContainText('Cash-up');
	await expect(links('Set up and help').first()).toContainText('Recall a batch');
	await expect(page.getByRole('navigation')).toContainText('Deliveries');
});
