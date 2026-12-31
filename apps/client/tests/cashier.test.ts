/** The tasks from the cashier test script, done by a machine on the real app. */
import { test, expect, PIN } from './till.ts';

test('1. two strips of Panadol, paid with a 5,000 note', async ({ till }) => {
	await till.open();
	await till.type('panadol');
	await till.key('Enter');
	await expect(till.total()).toContainText('1,000');
	await till.press('One more \u2066Paracetamol 500 mg\u2069');
	await till.press('Take payment');
	await till.type('5000');
	await expect(till.page.getByTestId('change')).toContainText('3,000');
	await till.key('Enter');
	await expect(till.cart()).toContainText('Give change');
	await expect(till.cart()).toContainText('3,000');
	expect(await till.stock('panadol')).toBe(3400 - 20);
});

test('2. fifteen loose capsules and a Coartem, by mobile money', async ({ till }) => {
	await till.open();
	await till.type('amox 500');
	await till.key('Enter');
	await till.press('Capsule');
	const qty = till.page.getByLabel('Quantity of \u2066Amoxicillin 500 mg\u2069');
	await till.click(qty);
	await till.type('15');
	await till.scan('8901003');
	await expect(till.total()).toContainText('16,500');
	await till.press('Take payment');
	await till.press('Mobile money');
	await expect(till.button('Money received')).toBeDisabled();
	await till.page.getByLabel('Transaction ID').fill('MP123456');
	await till.press('Money received');
	await expect(till.cart()).toContainText('No change to give');
	expect(await till.stock('amox 500')).toBe(920 - 15);
});

test('3. expired cream is refused, with a reason', async ({ till }) => {
	await till.open();
	await till.type('hydrocortisone');
	await till.key('Enter');
	await expect(till.message()).toContainText('cannot be sold');
	await expect(till.message()).toContainText('shelf');
	await expect(till.button('Take payment')).toBeDisabled();
});

test('4. a sale on hold comes back after serving someone else', async ({ till }) => {
	await till.open();
	await till.type('omeprazole');
	await till.key('Enter');
	await expect(till.message()).toContainText('counts 0 left');
	await till.press('Hold sale');
	await till.type('ors');
	await till.key('Enter');
	await expect(till.total()).toContainText('800');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await till.press(/Resume held/);
	await expect(till.total()).toContainText('4,200');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	expect((await till.core('product', { id: (await till.core('search', { query: 'omeprazole', limit: 1 }))[0].id })).alert).toBe('recount');
});

test('5. one strip comes back', async ({ till }) => {
	await till.open();
	await till.type('panadol');
	await till.key('Enter');
	await till.press('One more \u2066Paracetamol 500 mg\u2069');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await till.click(till.page.getByRole('link', { name: 'Receipts' }));
	await till.press(/T1-000001/);
	await expect(till.button('Choose what is coming back')).toBeDisabled();
	await till.press('One more \u2066Paracetamol 500 mg\u2069');
	await till.press('Wrong item');
	await till.press(/^Refund/);
	await till.pin();
	await expect(till.cart()).toContainText('Give back in cash');
	await expect(till.cart()).toContainText('1,000');
	expect(await till.stock('panadol'), 'set aside, not back in stock').toBe(3380);
});

test('6. staff count a delivery, the owner approves it', async ({ till }) => {
	await till.open('/receive');
	await till.page.getByLabel('Supplier').fill('Medical Stores');
	await till.scan('8901007');
	await expect(till.page.getByLabel(/Batch of/), 'the cursor is there first').toBeFocused();
	await till.page.getByLabel(/Batch of/).fill('M90');
	await till.page.getByLabel(/Expiry of/).fill('1128');
	await till.page.getByLabel(/Quantity of/).fill('10');
	await till.press('Send for approval');
	await expect(till.message()).toContainText('not in stock yet');
	expect(await till.stock('metformin')).toBe(120 * 14);
	await till.press(/Medical Stores/);
	await till.pin();
	await expect(till.page.getByLabel(/Cost of/)).toHaveValue('2,600');
	await expect(till.page.getByRole('main')).not.toContainText('Expires in');
	await till.press('Approve and add to stock');
	await expect(till.message()).toContainText('added to stock');
	expect(await till.stock('metformin')).toBe(130 * 14);
});

test('a new shop is ready for its first sale', async ({ till, page }) => {
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.open();
	await page.getByLabel('Shop name').fill('Hope Pharmacy');
	await till.press('Continue');
	await page.getByLabel('4 digits', { exact: true }).fill('1234');
	await page.getByLabel('Once more').fill('1234');
	await till.press('Continue');
	await expect(page.getByRole('main').getByRole('alert').first()).toContainText('easy to guess');
	await page.getByLabel('4 digits', { exact: true }).fill(PIN);
	await page.getByLabel('Once more').fill(PIN);
	await till.press('Continue');
	await expect(page.getByTestId('recovery')).toHaveText(/\w{4}-\w{4}-\w{4}/);
	await till.press('I wrote it down');
	await page.getByLabel('Type the last 4 characters').fill('0000');
	await expect(page.getByText('That is not the end of the code')).toBeVisible();
	await expect(till.button('Continue')).toBeDisabled();
	await till.press('Show the code again');
	await till.codeOnPaper();
	await till.press('Add your first product');
	await page.getByLabel('Medicine name').fill('Zinc sulphate');
	await page.getByLabel('Strength', { exact: true }).fill('20 mg');
	await page.getByLabel('Price of one Tablet').fill('250');
	await page.getByLabel('Price of one Strip').fill('2,500');
	await till.press('Save product');
	await expect(till.message()).toContainText('is saved');
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await expect(till.total()).toBeVisible();
	await till.type('zinc');
	await till.key('Enter');
	await expect(till.total()).toContainText('2,500');
});

test('the owner is warned about a delivery that expires soon', async ({ till, page }) => {
	await till.open('/receive');
	await page.getByLabel('Supplier').fill('Medical Stores');
	await till.scan('8901007');
	await expect(page.getByLabel(/Batch of/), 'the cursor is there first').toBeFocused();
	await page.getByLabel(/Batch of/).fill('M91');
	await page.getByLabel(/Expiry of/).fill('0427');
	await page.getByLabel(/Quantity of/).fill('10');
	await till.press('Send for approval');
	await till.press(/Medical Stores/);
	await till.pin();
	await expect(page.getByRole('main')).toContainText('Expires in 4 months');
});
