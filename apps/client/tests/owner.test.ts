/** The owner's evening, throwing medicine away, the receipt and the currency. */
import { fileURLToPath } from 'node:url';
import { test, expect } from './till.ts';

const PHOTO = fileURLToPath(new URL('../../../docs/images/sell.png', import.meta.url));

test('the evening page says what to do, and doing it takes the job away', async ({ till, page }) => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open('/reports');
	await till.pin();
	const main = page.getByRole('main');
	await expect(main).toContainText('less than last Wednesday at this time');
	await expect(main).toContainText('in time this month');
	const jobs = page.getByRole('region', { name: 'What to do next' });
	await expect(jobs).toContainText('Hydrocortisone 1%');
	await expect(jobs).toContainText('Count shelf');
	await till.click(jobs.getByRole('link', { name: /Throw away: .*Hydrocortisone/ }));

	const side = page.getByRole('complementary');
	await till.click(side.getByRole('button', { name: /Throw away batch .*H31/ }));
	await expect(side).toContainText('Follow the rules for medicine waste');
	await till.click(side.getByRole('button', { name: /Throw away .*11 × .?tube/ }));
	await expect(side).toContainText('Thrown away');
	await expect(side).toContainText(/−.?11 × .?tube 15 g/);
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await expect(jobs).toBeVisible();
	await expect(jobs).not.toContainText('Hydrocortisone');
	await expect(main).toContainText('Thrown away this month: ⁦UGX 46,200⁩');
	await till.click(jobs.getByRole('link', { name: /Count: Count shelf/ }));
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Count stock');
});

test('only a part of a batch can be thrown away, for a reason', async ({ till, page }) => {
	await till.open('/stock');
	await till.press(/Paracetamol/);
	const side = page.getByRole('complementary');
	await expect(side.getByRole('heading', { level: 2 })).toContainText('Paracetamol');
	await till.click(side.getByRole('button', { name: /Throw away batch/ }));
	await expect(side.getByRole('button', { name: /^Throw away .*340 × strip/ })).toBeDisabled();
	await till.press('Tablet');
	await side.getByLabel(/^Quantity of/).fill('4');
	await till.press('Damaged');
	await till.click(side.getByRole('button', { name: /^Throw away .*4 × tablet/ }));
	await till.pin();
	await expect(side).toContainText('Thrown away: Damaged');
	expect(await till.stock('paracetamol')).toBe(3396);
});

test('the receipt prints exactly what the preview shows', async ({ till, page }) => {
	await page.addInitScript(() => (window.print = () => document.body.setAttribute('data-printed', String(Number(document.body.dataset.printed ?? 0) + 1))));
	await till.open('/more/receipt');
	await till.pin();
	await page.getByLabel('Address').fill('Plot 12, Kampala Road\nKampala');
	await page.getByLabel('Tax number').fill('TIN 1000123456');
	await page.getByLabel('Message at the bottom').fill('Get well soon!');
	await page.getByLabel('Choose a logo').setInputFiles(PHOTO);
	await till.press('58 mm roll');
	await till.press('Large');
	await till.click(page.getByRole('group', { name: 'Copies' }).getByRole('button', { name: '2' }));
	await till.press('After every sale');
	await till.click(page.getByRole('group', { name: 'Batch and expiry' }).getByRole('button', { name: 'Yes' }));
	const preview = page.getByTestId('preview');
	for (const text of ['Plot 12, Kampala Road', 'TIN 1000123456', 'Get well soon!', 'P63 05/2028']) await expect(preview).toContainText(text);
	await expect(preview.locator('img')).toBeVisible();
	await till.press('Print a test');
	await expect(page.locator('body')).toHaveAttribute('data-printed', '1');
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('Saved.');

	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toBeVisible();
	await till.scan('8901011');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(page.locator('body'), 'printed without asking').toHaveAttribute('data-printed', '2');
	await page.emulateMedia({ media: 'print' });
	const paper = page.getByRole('region', { name: 'Receipt' });
	await expect(paper).toContainText('TIN 1000123456');
	await expect(paper).toContainText('P63 05/2028');
	await expect(paper.getByText('Get well soon!'), 'two copies').toHaveCount(2);
	expect(await paper.locator('div > div').first().evaluate((e) => Math.round(e.getBoundingClientRect().width / 3.7795))).toBe(48);
	await page.emulateMedia({ media: 'screen' });

	// The customer comes back: scanning the receipt opens the refund.
	await till.scan('T1-000001');
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Refund');
	await expect(page.getByRole('main')).toContainText('What is coming back?');
});

test('country and currency can be changed until money is recorded', async ({ till, page }) => {
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.open();
	await page.getByLabel('Shop name').fill('Hope Pharmacy');
	await till.press('Another country');
	await page.getByRole('combobox', { name: 'Country' }).selectOption({ label: 'Nigeria' });
	await expect(page.getByLabel('Currency')).toHaveValue('NGN');
	await till.press('Continue');
	await page.getByLabel('4 digits', { exact: true }).fill('2468');
	await page.getByLabel('Once more').fill('2468');
	await till.press('Continue');
	await till.codeOnPaper();
	await till.press('Go to Sell');
	await till.open('/stock/product');
	await page.getByLabel('Medicine name').fill('Zinc');
	await page.getByLabel('Price of one Tablet').fill('12.50');
	await till.press('Save product');
	await expect(till.message()).toContainText('is saved');

	await till.open('/more/settings');
	await till.pin();
	await page.getByRole('combobox', { name: 'Country' }).selectOption({ label: 'Kenya' });
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('Saved.');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(/Zinc/);
	await expect(till.total()).toContainText('KES 12.50');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');

	await till.open('/more/settings');
	await till.pin();
	await page.getByRole('combobox', { name: 'Country' }).selectOption({ label: 'Uganda' });
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('cannot change any more');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(page.getByRole('button', { name: /Zinc/ })).toContainText('KES 12.50');
});
