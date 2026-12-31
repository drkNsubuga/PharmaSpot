/** Ways a till can sell the wrong medicine or take the wrong money. The first prototype failed most of these. */
import { test, expect } from './till.ts';

test('Enter on an empty search, or twice, adds nothing extra', async ({ till }) => {
	await till.open();
	await till.key('Enter');
	await expect(till.button('Take payment')).toBeDisabled();
	await till.type('panadol');
	await till.key('Enter');
	await till.key('Enter');
	await expect(till.total()).toContainText('1,000');
});

test('a search with several matches never chooses for the cashier', async ({ till }) => {
	await till.open();
	await till.type('met');
	await till.key('Enter');
	await expect(till.message()).toContainText('2 products match');
	await expect(till.button('Take payment')).toBeDisabled();
	await till.key('ArrowDown');
	await till.key('ArrowDown');
	await till.key('Enter');
	await expect(till.cart()).toContainText('Metronidazole');
});

test('a scan works wherever the cursor is and never changes a field', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await till.button(/^One more/).focus();
	await till.scan('8901003');
	await expect(till.cart()).toContainText('Artemether');
	const qty = page.getByLabel('Quantity of \u2066Paracetamol 500 mg\u2069');
	await expect(qty).toHaveValue('1');
	await qty.focus();
	await till.scan('8901012');
	await expect(till.cart()).toContainText('Salbutamol');
	await expect(qty).toHaveValue('1');
	await expect(till.total()).toContainText('31,000');
});

test('scanning during payment goes back to the sale, so nothing is missed', async ({ till }) => {
	await till.open();
	await till.scan('8901010');
	await till.press('Take payment');
	await till.scan('8901010');
	await expect(till.total()).toContainText('1,600');
	await expect(till.button('Take payment')).toBeVisible();
});

test('an unknown barcode says so and keeps the sale', async ({ till }) => {
	await till.open();
	await till.scan('8901011');
	await expect(till.total()).toContainText('1,000');
	await till.scan('5550001112223');
	await expect(till.message()).toContainText('5550001112223');
	await expect(till.total()).toContainText('1,000');
});

test('two fast clicks on minus never touch another line', async ({ till, page }) => {
	await till.open();
	for (const code of ['8901003', '8901011', '8901010']) await till.scan(code);
	await expect(till.total()).toContainText('13,800');
	const less = page.getByLabel('One less \u2066Oral rehydration salts 20.5 g\u2069');
	await less.evaluate((b: HTMLButtonElement) => (b.click(), b.click()));
	await expect(till.total()).toContainText('13,000');
	await till.press('Undo');
	await expect(till.cart()).toContainText('Oral rehydration');
});

test('a double click on Complete sale charges once', async ({ till }) => {
	await till.open();
	await till.scan('8901011');
	await till.press('Take payment');
	await till.press('Exact');
	await till.button('Complete sale').evaluate((b: HTMLButtonElement) => (b.click(), b.click()));
	await expect(till.cart()).toContainText('Sale complete');
	expect(await till.core('receipts', { query: '' })).toHaveLength(1);
});

test('the change stays on the screen', async ({ till, page }) => {
	await till.open();
	await till.scan('8901011');
	await till.press('Take payment');
	await till.type('5000');
	await till.key('Enter');
	await page.waitForTimeout(6000);
	await expect(till.cart()).toContainText('4,000');
});

test('unclear amounts are refused, not guessed', async ({ till }) => {
	await till.open();
	await till.scan('8901011');
	await till.press('Take payment');
	for (const typed of ['1000.50', '12.5.0', 'abc', '-5000']) {
		await till.page.getByLabel('Cash received').fill(typed);
		await expect(till.button('Complete sale'), typed).toBeDisabled();
	}
});

test('a large discount needs the owner, and going back changes nothing', async ({ till }) => {
	await till.open();
	await till.scan('8901003');
	await till.press('Discount');
	await till.press(/20%/);
	await till.press('Back');
	await expect(till.total()).toContainText('12,000');
	await till.press(/20%/);
	await till.pin('1357');
	await expect(till.page.getByRole('dialog')).toContainText('Tries left');
	await till.pin();
	await expect(till.total()).toContainText('9,600');
});

test('sales figures are hidden again after returning to Sell', async ({ till, page }) => {
	await till.open('/reports');
	await till.pin();
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Wednesday');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await expect(page.getByLabel('Owner PIN, 4 digits')).toBeVisible();
});

test('typing after a click on a button still searches', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await till.button(/^One more/).focus();
	await till.type('ors');
	await till.key('Enter');
	await expect(till.cart()).toContainText('Oral');
	expect(await page.getByRole('main').getByRole('textbox').inputValue()).toBe('');
});

test('a sale that could not be put on hold stays on the screen', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await expect(till.total()).toContainText('1,000');
	await page.route('**/call', (r) => (r.request().postDataJSON().name === 'hold' ? r.fulfill({ status: 422, json: { code: 'storage', about: 'disk full' } }) : r.continue()));
	await till.press('Hold sale');
	await expect(till.total()).toContainText('1,000');
	await expect(till.page.getByText('disk full')).toBeVisible();
});

test('the arrow keys choose from the list, and a second Enter adds nothing', async ({ till }) => {
	await till.open();
	await expect(till.button(/Paracetamol/)).toBeVisible();
	await till.key('ArrowDown');
	await till.key('Enter');
	await till.key('Enter');
	await expect(till.cart().getByLabel(/^Quantity of/)).toHaveValue('1');
	await expect(till.cart().getByLabel(/^Quantity of/)).toHaveCount(1);
});

test('the sale survives a look at the stock, and the power going off', async ({ till, page }) => {
	await till.open();
	await till.scan('8901003');
	await expect(till.cart()).toContainText('Artemether');
	const total = await till.total().textContent();
	await till.click(page.getByRole('link', { name: 'Stock', exact: true }));
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Stock');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toHaveText(total!);
	await page.reload();
	await expect(till.message()).toContainText('still open');
	await expect(till.total()).toHaveText(total!);
});

test('paying again after the power went off never charges twice', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await till.press('Take payment');
	await till.press('Exact');
	// The sale is saved, but the till goes dark before the answer arrives.
	await page.route('**/call', async (r) => {
		if (r.request().postDataJSON().name !== 'sale_complete') return r.continue();
		await r.fetch();
		return r.abort();
	});
	await till.press('Complete sale');
	await expect.poll(async () => (await till.core('receipts', { query: '' })).length).toBe(1);
	await page.unroute('**/call');
	await page.reload();
	await expect(till.message()).toContainText('still open');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	expect((await till.core('receipts', { query: '' })).length).toBe(1);
	till.expected.push('Failed to load', 'Failed to fetch');
});

test('quick taps on + all count', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	const more = till.button(/^One more/);
	await expect(more).toBeVisible();
	await more.evaluate((b: HTMLElement) => { for (let i = 0; i < 5; i++) b.click(); });
	await expect(page.getByLabel(/^Quantity of/)).toHaveValue('6');
	await expect(till.total()).toContainText('6,000');
});

test('changing the pack keeps the cursor in the quantity', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	const qty = page.getByLabel(/^Quantity of/);
	await qty.focus();
	await page.getByRole('radio', { name: 'Tablet' }).or(till.button('Tablet')).first().evaluate((b: HTMLElement) => b.click());
	await expect(till.total()).toContainText('100');
	await expect(qty).toBeFocused();
});

test('a copy brings the shop back, after a warning and the PIN', async ({ till, page }) => {
	await till.open('/more/backup');
	await till.press('Make a copy now');
	await expect(till.message()).toContainText('made and checked');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toBeVisible();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.open('/more/backup');
	await till.press('Restore…');
	await expect(page.getByRole('list', { name: 'Backups' })).toContainText('Everything after this copy disappears');
	await till.press('Restore');
	await till.pin();
	await expect(till.total()).toBeVisible();
	expect(await till.core('receipts', { query: '' })).toEqual([]);
	expect((await till.core('backups')).list).toHaveLength(2);
});

test('the printed receipt holds the sale and nothing else', async ({ till, page }) => {
	await page.addInitScript(() => (window.print = () => document.body.setAttribute('data-printed', '')));
	await till.open();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await till.press('Print receipt');
	await expect(page.locator('[data-printed]')).toBeAttached();
	const receipt = page.getByRole('region', { name: 'Receipt' });
	await expect(receipt).toBeHidden();
	await page.emulateMedia({ media: 'print' });
	await expect(receipt).toContainText('Artemether');
	await expect(receipt).toContainText('T1-000001');
	await expect(receipt).toContainText('12,000');
	await expect(receipt).toContainText('30/12/2026');
	await expect(page.getByRole('navigation')).toBeHidden();
});

test('digits typed before the payment box opens are not lost', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await expect(till.total()).toContainText('1,000');
	// A slow computer: every price takes half a second.
	await page.route('**/call', async (r) => {
		if (r.request().postDataJSON().name === 'sale_quote') await new Promise((go) => setTimeout(go, 500));
		await r.continue();
	});
	await till.press(/^One more/);
	await till.press('Take payment');
	await till.type('15000');
	await expect(page.getByTestId('change')).toContainText('13,000');
	await expect(page.getByLabel(/^Scan, or search/)).toHaveValue('');
});
