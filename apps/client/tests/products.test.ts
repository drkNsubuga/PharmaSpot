/** Several barcodes for one product, and changing the shelf and the strength of many products at once. */
import AxeBuilder from '@axe-core/playwright';
import { createHash } from 'node:crypto';
import { crc32 } from 'node:zlib';
import { test, expect, type Till } from './till.ts';

const PIECE = [{ name: 'Piece', size: 1, price: 1000 }];
/** Products as they come from 1.x: the strength in the name, no shelf. */
async function old(till: Till, ...names: string[]) {
	const out: string[] = [];
	for (const name of names) out.push((await till.core('save_product', { input: { id: null, name, strength: '', form: 'other', brand: '', shelf: '', low: 0, zero_rule: 'warn', units: PIECE, barcodes: [] } })).id);
	return out;
}

/** A small zip without compression. */
function zip(files: Record<string, Buffer>): Buffer {
	const [parts, index]: [Buffer[], Buffer[]] = [[], []];
	let at = 0;
	for (const [name, content] of Object.entries(files)) {
		const about = Buffer.alloc(26);
		about.writeUInt16LE(20, 0);
		about.writeUInt32LE(crc32(content), 10);
		about.writeUInt32LE(content.length, 14);
		about.writeUInt32LE(content.length, 18);
		about.writeUInt16LE(name.length, 22);
		const place = Buffer.alloc(14);
		place.writeUInt32LE(at, 10);
		const local = Buffer.concat([Buffer.from('PK\x03\x04'), about, Buffer.from(name), content]);
		index.push(Buffer.from('PK\x01\x02\x14\x00'), about, place, Buffer.from(name));
		parts.push(local);
		at += local.length;
	}
	const [list, end] = [Buffer.concat(index), Buffer.alloc(18)];
	end.writeUInt16LE(Object.keys(files).length, 4);
	end.writeUInt16LE(Object.keys(files).length, 6);
	end.writeUInt32LE(list.length, 8);
	end.writeUInt32LE(at, 12);
	return Buffer.concat([...parts, list, Buffer.from('PK\x05\x06'), end]);
}
/** A backup as 1.x makes it, with one product. */
function v1Backup(settings: object): Buffer {
	const row = (r: object) => Buffer.from(`${JSON.stringify(r)}\n`);
	const inner = zip({ 'databases/inventory.db': row({ _id: 1, name: 'Soap', price: '1000', quantity: '5', stock: 1 }), 'databases/settings.db': row({ _id: 1, settings: { store: 'S', ...settings } }) });
	return zip({ 'backup.zip': inner, 'sha256.txt': Buffer.from(createHash('sha256').update(inner).digest('hex')) });
}

test('a strip and a box get their own barcodes by scanning, and sell the right pack everywhere', async ({ till, page }) => {
	await till.open('/stock');
	const [p] = await till.core('search', { query: 'paracetamol', limit: 1 });
	await till.open(`/stock/product?id=${p.id}`);
	const one = page.getByLabel('Barcode, scan it or leave empty');
	await expect(one).toHaveValue('8901011');
	await page.getByLabel('How many in one Box').fill('100');
	await page.getByLabel('Price of one Box').fill('9000');
	await page.getByLabel('Shelf').click(); // the scanner types into another box
	await till.scan('0012345678905');
	await expect(page.getByLabel('Shelf')).toHaveValue('A2');
	await expect(page.getByRole('textbox', { name: 'Barcode 1' })).toHaveValue('8901011');
	await expect(page.getByRole('textbox', { name: 'Barcode 2' })).toHaveValue('0012345678905');
	await till.scan('0012345678905');
	await expect(page.getByRole('main')).toContainText('This barcode is already here');
	await till.scan('8901002');
	await expect(page.getByRole('main'), 'refused at once, by name').toContainText(/This barcode belongs to .*Amoxicillin 500 mg/);
	await expect(page.getByRole('textbox', { name: 'Barcode 3' })).toHaveCount(0);
	const sells = page.getByRole('group', { name: 'A scan of barcode 2 sells' });
	await expect(sells.getByRole('button', { name: 'Strip', pressed: true })).toBeVisible();
	await till.click(sells.getByRole('button', { name: 'Box' }));
	await till.press('Save product');
	await till.pin();
	await expect(page).toHaveURL(/\/stock\?id/);
	const saved = await till.core('product', { id: p.id });
	expect([saved.barcodes, saved.scans]).toEqual([['0012345678905', '8901011'], { '0012345678905': 100 }]);

	// Sell: a box, then a strip.
	await till.open('/');
	await till.scan('0012345678905');
	await expect(till.total()).toContainText('9,000');
	await till.scan('8901011');
	await expect(till.total()).toContainText('10,000');
	await till.scan('12345678905'); // a scanner that leaves the zeros out
	await expect(till.total()).toContainText('19,000');

	// Stock: opens the product, wherever the cursor is.
	await till.open('/stock');
	const details = page.getByRole('complementary');
	for (const code of ['0012345678905', '8901011']) {
		await till.press(/Metformin/);
		await expect(details.getByRole('heading', { level: 2 })).toContainText('Metformin');
		await page.getByLabel('Search by name').fill('metf');
		await till.scan(code);
		await expect(details.getByRole('heading', { level: 2 })).toContainText('Paracetamol');
		await expect(page.getByLabel('Search by name')).toHaveValue('');
	}
	await till.scan('999999999');
	await expect(page.getByRole('main')).toContainText('is not in your products');

	// Deliveries: the pack that was scanned.
	await till.open('/receive');
	await till.scan('0012345678905');
	const packs = page.getByRole('group', { name: /^Unit for .*Paracetamol/ });
	await expect(packs.getByRole('button', { name: 'Box', pressed: true })).toBeVisible();
	await till.scan('8901011');
	await expect(packs).toHaveCount(2);
	await expect(packs.first().getByRole('button', { name: 'Strip', pressed: true })).toBeVisible();
	await till.scan('8901002');
	await expect(page.getByRole('group', { name: /^Unit for .*Amoxicillin/ }).getByRole('button', { name: 'Strip', pressed: true }), 'one barcode: the biggest pack').toBeVisible();
});

test('one barcode or none is as short as before, and a barcode can be taken away', async ({ till, page }) => {
	await till.open('/stock/product');
	const main = page.getByRole('main');
	const one = page.getByLabel('Barcode, scan it or leave empty');
	await expect(main.getByRole('heading', { name: 'Barcodes' })).toHaveCount(0);
	await expect(till.button('More barcodes, or another pack'), 'nothing to choose yet').toHaveCount(0);
	await till.scan('0077700');
	await expect(one).toHaveValue('0077700');
	await one.fill('8901002');
	await one.press('Tab');
	await expect(main, 'typed by hand').toContainText(/This barcode belongs to .*Amoxicillin/);
	await one.fill('0077700');
	await one.press('Tab');
	await expect(main).not.toContainText('This barcode belongs to');
	await till.press('More barcodes, or another pack');
	await expect(page.getByRole('textbox', { name: 'Barcode 2' })).toBeFocused();
	await till.type('00888');
	await page.getByLabel('Medicine name').fill('Zinc');
	await page.getByLabel('Price of one Tablet').fill('100');
	await till.press('Add another barcode');
	await till.scan('00999');
	await expect(page.getByRole('textbox', { name: 'Barcode 3' })).toHaveValue('00999');
	await till.press('Remove barcode 1');
	// It waits like the rest of an unfinished product.
	await till.open('/');
	await till.open('/stock/product');
	await expect(page.getByRole('textbox', { name: 'Barcode 1' })).toHaveValue('00888');
	await till.press('Add another barcode'); // left empty
	await till.press('Save product');
	await expect(till.message()).toContainText('is saved');
	await expect(one, 'ready for the next product').toHaveValue('');
	const [zinc] = await till.core('search', { query: 'zinc', limit: 1 });
	expect(zinc.barcodes).toEqual(['00888', '00999']);
});

test('the owner puts many products on one shelf', async ({ till, page }) => {
	await till.open('/more');
	await old(till, 'Soap', 'Plaster', 'Cotton wool');
	await till.click(page.getByRole('link', { name: /Shelves and strengths/ }));
	await till.pin();
	const main = page.getByRole('main');
	const list = page.getByRole('list', { name: 'Products' });
	await till.press('No shelf 3');
	await expect(list.getByRole('checkbox')).toHaveCount(3);
	await expect(till.button('Save'), 'nothing is ticked').toBeDisabled();
	await page.getByLabel('Search by name').fill('soap');
	await list.getByRole('checkbox', { name: /Soap/ }).check();
	await page.getByLabel('Search by name').fill('pla');
	await list.getByRole('checkbox', { name: /Plaster/ }).check();
	await expect(till.button('Save'), 'no shelf yet').toBeDisabled();
	await page.getByRole('combobox', { name: 'Shelf' }).fill('E 1');
	await till.press('Save');
	await expect(main).toContainText(/Now on shelf .E 1.: 2/);
	await page.getByLabel('Search by name').fill('');
	await expect(list.getByRole('checkbox')).toHaveCount(1);
	expect((await till.core('search', { query: 'soap', limit: 1 }))[0].shelf).toBe('E 1');
	await till.open('/more/past');
	await till.pin().catch(() => {});
	await till.press('Changes');
	await expect(main).toContainText(/Put on shelf .E 1.\. Products: .2/);
});

test('strengths leave the names only line by line, and only when the owner saves', async ({ till, page }) => {
	await till.open('/more');
	const [para, , , cream] = await old(till, 'Panadol 500mg', 'Amoxil 125mg/5ml 100ml', 'Vitamin C 1000', 'Betnovate 0,1 %');
	await till.open('/more/many');
	await till.pin();
	await till.press('Strength');
	const main = page.getByRole('main');
	const row = (name: string) => page.getByRole('row').filter({ hasText: name });
	await expect(main).toContainText('a wrong strength can harm a patient');
	await expect(row('Panadol').getByRole('checkbox'), 'nothing is ticked for you').not.toBeChecked();
	await expect(page.getByLabel(/^New name for .Amoxil/)).toHaveValue('Amoxil 100ml');
	await expect(page.getByLabel(/^Strength of .Amoxil/)).toHaveValue('125mg/5ml');
	await expect(row('Vitamin C')).toHaveCount(0);
	await row('Panadol').getByRole('checkbox').check();
	const strength = page.getByLabel(/^Strength of .Betnovate/);
	await strength.fill('1 %');
	await expect(row('Betnovate')).toContainText('These are not the numbers of the old name');
	await strength.fill('0.1%');
	await expect(row('Betnovate')).not.toContainText('These are not the numbers');
	await expect(row('Betnovate').getByRole('checkbox'), 'a correction counts').toBeChecked();
	expect((await till.core('product', { id: para })).strength).toBe('');
	await till.press('Save');
	await expect(main).toContainText('Names and strengths saved: 2');
	const [a, b] = [await till.core('product', { id: para }), await till.core('product', { id: cream })];
	expect([a.name, a.strength, b.name, b.strength]).toEqual(['Panadol', '500mg', 'Betnovate', '0.1%']);

	await till.press('Not sure 1');
	await expect(page.getByLabel(/^Strength of .Vitamin C/), 'no guess').toHaveValue('');
	await row('Vitamin C').getByRole('checkbox').check();
	await till.press('Save');
	await expect(main).toContainText(/Vitamin C 1000.* still needs a strength/);
	await page.getByLabel(/^New name for .Vitamin C/).fill('Vitamin C');
	await page.getByLabel(/^Strength of .Vitamin C/).fill('1000 mg');
	await till.press('Save');
	await expect(main).toContainText('Names and strengths saved: 1');
	await till.open('/more/past');
	await till.pin().catch(() => {});
	await till.press('Changes');
	await expect(main).toContainText(/Name and strength separated: ..Panadol 500mg.. is now ..Panadol, 500mg/);
});

test('two products cannot become the same', async ({ till, page }) => {
	await till.open('/more');
	const ids = await old(till, 'Aspirin 75mg', 'Aspirin 75 mg', 'Iron 60mg');
	await till.open('/more/many');
	await till.pin();
	await till.press('Strength');
	const main = page.getByRole('main');
	await expect(page.getByRole('row').filter({ hasText: 'This would be the same product as' })).toHaveCount(2);
	await till.press('Tick these 1');
	await expect(main, 'only the clear one').toContainText('1 ticked');
	for (const box of await page.getByRole('row').filter({ hasText: 'Aspirin' }).getByRole('checkbox').all()) await box.check();
	await till.press('Save');
	await expect(page.getByRole('alert')).toContainText(/Two products would both be .Aspirin 75 ?mg.*Nothing was saved/);
	for (const id of ids) expect((await till.core('product', { id })).strength).toBe('');
	await page.getByLabel(/^New name for .Aspirin 75mg/).fill('Aspirin Cardio');
	await till.press('Save');
	await expect(main).toContainText('Names and strengths saved: 3');
	await expect(page.getByRole('alert')).toHaveCount(0);
});

test('staff cannot change many products', async ({ till, page }) => {
	await till.open('/more/many');
	await expect(page.getByRole('dialog')).toContainText('Changing many products is for the owner');
	expect((await till.core('products_shelf', { ids: [], shelf: 'A' })).code).toBe('owner_needed');
	expect((await till.core('strengths')).code).toBe('owner_needed');
});

test('a shop that charged VAT in 1.x is warned before and after the move', async ({ till, page }) => {
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.open();
	await till.core('setup', { input: { name: 'S', country: 'UG', currency: 'UGX', decimals: 0, language: 'en', time_zone: 'Africa/Kampala', pin: '2468' } });
	await till.open('/more/move');
	await page.getByLabel('Choose the backup file').setInputFiles({ name: 'backup.zip', mimeType: 'application/zip', buffer: v1Backup({ charge_tax: true, percentage: '18' }) });
	const main = page.getByRole('main');
	await expect(main).toContainText(/Your 1.x prices are without VAT. 1.x added .18%.* to them at the till/);
	await till.press('Bring everything over');
	await till.pin();
	await expect(till.cart()).toContainText('Everything is here');
	await expect(till.cart()).toContainText('Raise your prices before you sell');
	await expect(main).not.toContainText('After the move');
	expect((await till.core('search', { query: 'soap', limit: 1 }))[0].units[0].price, 'never by itself').toBe(1000);
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
	expect(violations.map((v) => v.id)).toEqual([]);
});

for (const lang of ['en', 'x-long', 'ar'])
	test(`lines with warnings and lists of barcodes fit and are accessible in ${lang}`, async ({ till, page }) => {
		test.slow();
		await till.open();
		await old(till, 'Aspirin 75mg', 'Aspirin 75 mg', 'Hydroxychloroquine-sulphate-prolonged-release 200mg/5ml', 'أسبرين 75 ملغ');
		const [p] = await till.core('search', { query: 'paracetamol', limit: 1 });
		await till.core('owner_unlock', { pin: '2468' });
		await till.core('save_product', { input: { ...p, picture: null, barcodes: ['8901011', '0012345678905'], scans: { '0012345678905': 1 } } });
		for (const width of [412, 1366])
			for (const path of ['/more/many', `/stock/product?id=${p.id}`]) {
				await page.setViewportSize({ width, height: 800 });
				await till.core('owner_unlock', { pin: '2468' });
				await till.open(path, lang);
				await expect(page.locator('main h1')).toBeVisible();
				// Letters are wider on some computers and phones.
				await page.addStyleTag({ content: '* { font-family: Verdana, "DejaVu Sans", sans-serif !important; }' });
				if (path === '/more/many') {
					await page.locator('main').getByRole('group').first().getByRole('button').nth(1).click();
					await page.locator('td input').first().fill('Aspirin 7');
				}
				await page.waitForTimeout(300);
				expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), `${path} at ${width}`).toBeLessThanOrEqual(0);
				const cut = await page.evaluate(() => [...document.querySelectorAll('main button, main input')].filter((e) => e.checkVisibility() && !e.closest('.sr-only') && (e.getBoundingClientRect().right > innerWidth + 1 || e.getBoundingClientRect().left < -1)).map((e) => e.getAttribute('aria-label') ?? e.textContent));
				expect(cut, `${path} at ${width}`).toEqual([]);
				await page.screenshot({ path: test.info().outputPath(`${width}-${path.length}.png`) });
				if (lang !== 'en') continue;
				const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
				expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`), `${path} at ${width}`).toEqual([]);
			}
	});
