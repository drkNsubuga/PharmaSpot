/** Ways a till can sell the wrong medicine or take the wrong money. The first prototype failed most of these. */
import { fileURLToPath } from 'node:url';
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

test('two scans right after each other do not change a field, even if the cursor moved', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	const qty = page.getByLabel('Quantity of \u2066Paracetamol 500 mg\u2069');
	await expect(qty).toHaveValue('1');
	await till.button(/^One more/).focus();
	await qty.evaluate((box) => window.addEventListener('keydown', (e) => e.key === 'Enter' && box.focus(), true));
	await till.scan('8901003');
	await till.scan('8901012');
	await expect(till.cart()).toContainText('Salbutamol');
	await expect(till.cart()).toContainText('Artemether');
	await expect(qty).toHaveValue('1');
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
	for (const typed of ['1000.50', '12.5.0', 'abc']) {
		await till.page.getByLabel('Cash received').fill(typed);
		await expect(till.button('Complete sale'), typed).toBeDisabled();
	}
	const box = till.page.getByLabel('Cash received');
	await box.fill('');
	await till.type('25000');
	await expect(box).toHaveValue('25,000');
	await till.key('ArrowLeft');
	await till.key('ArrowLeft');
	await till.type('7');
	await expect(box, 'the cursor stays at the same digit').toHaveValue('250,700');
	await box.fill('');
	await till.type('1000.50');
	await expect(box, 'the point stays, so nobody pays 100,050').toHaveValue('1,000.50');
	await expect(till.button('Complete sale')).toBeDisabled();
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

test('what sells most comes first, and a search shows the normal list', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open();
	const tiles = page.getByRole('list', { name: 'Sold most here' });
	await expect(tiles.getByRole('button').first()).toContainText('Paracetamol');
	await expect(tiles.getByRole('button').first(), 'strength is always shown').toContainText('500 mg');
	await expect(tiles).not.toContainText('Hydrocortisone');
	await tiles.getByRole('button').first().click();
	await expect(till.total()).toContainText('1,000');
	await till.type('amox');
	await expect(tiles).toHaveCount(0);
	await expect(page.getByRole('list', { name: 'Products' }).getByRole('button')).toHaveCount(2);
});

test('an unknown barcode can be added while the customer waits', async ({ till, page }) => {
	await till.open();
	await till.scan('8901003');
	await till.scan('6009601234567');
	await expect(till.message()).toContainText('not in your products');
	await till.press('Add this product');
	await expect(page.getByLabel('Barcode, scan it or leave empty')).toHaveValue('6009601234567');
	await page.getByLabel('Medicine name').fill('Ciprofloxacin');
	await page.getByLabel('Strength', { exact: true }).fill('500 mg');
	await page.getByLabel('Price of one Tablet').fill('300');
	await page.getByLabel('Price of one Strip').fill('2800');
	await till.press('Save product');
	await expect(till.total(), 'back in the same sale, with both items').toContainText('14,800');
});

test('holding + repeats, and letting go does not add one more', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	const qty = page.getByLabel(/^Quantity of/);
	await expect(qty).toBeVisible();
	await till.button(/^One more/).hover();
	await page.mouse.down();
	await expect.poll(async () => Number(await qty.inputValue())).toBeGreaterThan(5);
	await page.mouse.up();
	const now = await qty.inputValue();
	await page.waitForTimeout(500);
	await expect(qty).toHaveValue(now);
	await till.press(/^One more/);
	await expect(qty).toHaveValue(String(Number(now) + 1));
	await till.button(/^One less/).hover();
	await page.mouse.down();
	await page.waitForTimeout(450 + 90 * (Number(now) + 8));
	await page.mouse.up();
	await expect(qty, 'holding − stops at 1').toHaveValue('1');
});

test('an impossible month is explained at the box', async ({ till, page }) => {
	await till.open('/receive');
	await page.getByLabel('Supplier').fill('Medical Stores');
	await till.scan('8901007');
	await expect(page.getByLabel(/Batch of/), 'the cursor is there first').toBeFocused();
	await page.getByLabel(/Batch of/).fill('M1');
	await page.getByLabel(/Quantity of/).fill('5');
	const expiry = page.getByLabel(/Expiry of/);
	await expiry.fill('13/2027');
	await expiry.blur();
	await expect(expiry).toHaveAccessibleDescription(/not a month and year/);
	await expect(till.button('Send for approval')).toBeDisabled();
	await expiry.fill('1227');
	await expiry.blur();
	await expect(till.button('Send for approval')).toBeEnabled();
});

test('the look and the sounds are chosen for this computer', async ({ till, page }) => {
	await page.addInitScript(() => {
		const start = OscillatorNode.prototype.start;
		OscillatorNode.prototype.start = function (...a) { document.body.dataset.tones = String(Number(document.body.dataset.tones ?? 0) + 1); start.apply(this, a); };
	});
	await till.open('/more');
	await till.press('Dark');
	await expect(page.locator('html')).toHaveAttribute('data-look', 'dark');
	await page.reload();
	await expect(page.locator('html')).toHaveAttribute('data-look', 'dark');
	await till.press('Automatic');
	await expect(page.locator('html')).toHaveAttribute('data-look', 'light');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toBeVisible();
	await till.scan('8901003');
	await expect(page.locator('body')).toHaveAttribute('data-tones', '1');
	await till.scan('000000');
	await expect(page.locator('body'), 'a problem sounds different').toHaveAttribute('data-tones', '3');
	await till.click(page.getByRole('link', { name: 'More', exact: true }));
	await till.press('Off');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toBeVisible();
	await till.scan('8901003');
	await expect(till.total()).toContainText('24,000');
	await expect(page.locator('body')).toHaveAttribute('data-tones', '3');
});

test('sounds come back after the speaker was unplugged', async ({ till, page }) => {
	await page.addInitScript(() => {
		const Real = AudioContext;
		const made: AudioContext[] = ((window as unknown as { made: AudioContext[] }).made = []);
		window.AudioContext = class extends Real { constructor() { super(); made.push(this); } };
	});
	const made = () => page.evaluate(() => (window as unknown as { made: AudioContext[] }).made.length);
	await till.open();
	await till.scan('8901003');
	await expect.poll(made).toBe(1);
	await page.evaluate(() => (window as unknown as { made: AudioContext[] }).made[0].dispatchEvent(new Event('error')));
	await till.scan('8901004');
	await expect.poll(made).toBe(2);
	await till.scan('8901007');
	await expect(till.cart()).toContainText('Metformin');
	expect(await made(), 'a speaker that works is kept').toBe(2);
});

test('the history of a product shows what left and what came', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open('/stock');
	await till.press(/Cetirizine/);
	const details = page.getByRole('complementary');
	await expect(details).toContainText('Sold');
	await expect(details).toContainText('−\u20661 × strip');
	await expect(details).not.toContainText('below zero');
});

test('a picture is made small, shown where people choose, and only the owner changes it', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	const photo = fileURLToPath(new URL('../../../docs/images/sell.png', import.meta.url));
	const id = (await (await till.open(), till.core('search', { query: 'paracetamol', limit: 1 })))[0].id;
	await till.open('/stock/product?id=' + id);
	await expect(page.getByLabel('Medicine name')).toHaveValue('Paracetamol');
	const choose = page.getByLabel('Choose a picture');
	await choose.setInputFiles({ name: 'box.png', mimeType: 'image/png', buffer: Buffer.from('not a picture') });
	await expect(page.getByRole('complementary')).toContainText('not a picture that PharmaSpot can open');
	await choose.setInputFiles(photo);
	await expect(page.getByRole('img', { name: 'Picture of Paracetamol' })).toBeVisible();
	await till.press('Save product');
	await till.pin();
	await expect(page).toHaveURL(/\/stock\?id/);
	await expect(page.getByRole('complementary').getByRole('img', { name: /Picture of .*Paracetamol/ })).toBeVisible();
	const saved: string = (await till.core('pictures', { ids: [id] }))[id];
	expect(saved).toMatch(/^data:image\/jpeg/);
	expect(saved.length, 'a small file').toBeLessThan(40_000);

	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	const tile = page.getByRole('list', { name: 'Sold most here' }).getByRole('button').first();
	await expect(tile.locator('img')).toBeVisible();
	await expect(tile, 'the name and strength are never replaced').toContainText('500 mg');
	const others = page.getByRole('list', { name: 'Sold most here' }).getByRole('button').nth(1);
	await expect(others.locator('img')).toHaveCount(0);

	await till.open('/stock/product?id=' + id);
	await till.press('Remove');
	await till.press('Save product');
	await till.pin();
	await expect(page).toHaveURL(/\/stock\?id/);
	expect(await till.core('pictures', { ids: [id] })).toEqual({});
});

test('a picture can be pasted or dropped', async ({ till, page }) => {
	await till.open('/stock/product');
	await page.getByLabel('Medicine name').fill('Balm');
	const give = (how: 'paste' | 'drop') =>
		page.evaluate(async (how) => {
			const canvas = Object.assign(document.createElement('canvas'), { width: 900, height: 600 });
			const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done));
			const data = new DataTransfer();
			data.items.add(new File([blob!], 'x.png', { type: 'image/png' }));
			if (how === 'paste') window.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data }));
			else document.querySelector('[aria-label="Picture, optional"]')!.dispatchEvent(new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true }));
		}, how);
	const picture = page.getByRole('img', { name: 'Picture of Balm' });
	for (const how of ['paste', 'drop'] as const) {
		await give(how);
		await expect(picture, how).toBeVisible();
		expect(await picture.evaluate((i: HTMLImageElement) => [i.naturalWidth, i.naturalHeight])).toEqual([320, 213]);
		await till.press('Remove');
		await expect(picture).toHaveCount(0);
	}
});
