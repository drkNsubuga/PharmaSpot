/** The phone rings: a batch is dangerous. From the call to a stopped sale must take seconds. */
import { test, expect, type Till } from './till.ts';

const sell = async (till: Till, name: RegExp) => {
	await till.click(till.page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(name);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
};

test('a cashier stops a batch, and everybody sees it', async ({ till, page, context }) => {
	await context.grantPermissions(['clipboard-read', 'clipboard-write']);
	await till.open();
	await sell(till, /Paracetamol/); // batch P63
	await till.press(/Paracetamol/); // the next customer already has it in the open sale
	await expect(till.total()).toContainText('1,000');

	till.actions = 0;
	await till.click(page.getByRole('link', { name: 'More', exact: true }));
	await till.click(page.getByRole('link', { name: /Recall a batch/ }));
	await page.getByLabel('Batch number').fill('p-63');
	const main = page.getByRole('main');
	await till.click(main.getByRole('button', { name: /Paracetamol/ }));
	await till.press('Stop the sale now');
	expect(till.actions, 'four clicks and the number').toBe(4);
	await expect(main).toContainText('The sale is stopped');
	await expect(main).toContainText(/339 × strip/);
	await expect(main).toContainText('A2');
	await expect(main).toContainText('T1-000001');
	await expect(main).toContainText('Opening stock');
	await till.press('Copy the list');
	const text = await page.evaluate(() => navigator.clipboard.readText());
	expect(text).toMatch(/^Sunrise Pharmacy, Recall a batch, Paracetamol 500 mg, Batch P63\r?\n/);
	expect(text).toContain('T1-000001\t');

	// The open sale cannot be finished, and nobody can add it again.
	await till.click(page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(main.or(till.cart()).first()).toContainText('a batch is recalled');
	await till.press('Back');
	await till.press('Empty the sale');
	await till.press(/^.?Paracetamol/);
	await expect(main).toContainText('cannot be sold');
	await expect(main).toContainText(/Batch .?P63.? is recalled/);
	await expect(till.cart()).toContainText('Ready for the next customer');

	// The owner sees it first in the evening, and takes it out of stock.
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await till.pin();
	await expect(main.getByRole('listitem').filter({ hasText: 'is recalled and still here' })).toBeVisible();
	await till.click(main.getByRole('listitem').filter({ hasText: 'is recalled and still here' }).getByRole('link'));
	await till.click(main.getByRole('link', { name: 'Take it out of stock' }));
	const side = page.getByRole('complementary');
	await expect(side).toContainText('Recalled');
	await till.click(side.getByRole('button', { name: /Throw away batch .*P63/ }));
	await expect(side.getByRole('button', { name: 'Recalled', pressed: true }), 'the reason is chosen already').toBeVisible();
	await till.click(side.getByRole('button', { name: /^Throw away .*339 × strip/ }));
	await expect(side).toContainText('Nothing in stock');
});

test('with a good batch left, selling goes on with a clear warning', async ({ till, page }) => {
	await till.open();
	const [p] = await till.core('search', { query: 'metformin', limit: 1 });
	await till.core('owner_unlock', { pin: '2468' });
	const id = await till.core('delivery_count', { input: { id: null, supplier: 'Medical Stores', invoice: '7', lines: [{ product_id: p.id, unit: 1, batch: 'NEW9', expires: '09/2028', qty: 5 }] } });
	await till.core('delivery_approve', { input: { id, stated: null, costs: [2600] } });
	await till.core('recall_start', { product: p.id, code: 'M40' });
	await page.reload();
	await till.press(/Metformin/);
	const main = page.getByRole('main');
	await expect(main).toContainText(/Take batch .?NEW9.?\. NOT batch .?M40.?: it is recalled/);
	await expect(till.cart()).toContainText('Metformin');
	await till.open('/receive');
	await page.getByLabel('Supplier').fill('Medical Stores');
	await till.scan('8901007');
	await expect(page.getByLabel(/Batch of/), 'the cursor is there first').toBeFocused();
	await page.getByLabel(/Batch of/).fill('m-40');
	await page.getByLabel(/Expiry of/).fill('02/2028');
	await page.getByLabel(/Quantity of/).fill('3');
	await till.press('Send for approval');
	await expect(main).toContainText('is recalled. Do not accept it');
});

test('a number that never came in says so, and only the owner allows a batch again', async ({ till, page }) => {
	await till.open('/more/recall');
	const main = page.getByRole('main');
	await page.getByLabel('Batch number').fill('ZZ1');
	await expect(main).toContainText(/Batch .?ZZ1.? never came into your shop/);
	await page.getByLabel('Batch number').fill('A2');
	await till.click(main.getByRole('button', { name: /Amoxicillin 500/ }));
	await till.press('Stop the sale now');
	await till.press('Allow this batch again');
	await till.pin();
	await expect(main).toContainText('This batch can still be sold');
	await till.press('Back');
	await expect(main.getByRole('listitem')).toHaveCount(1);
	await page.getByLabel('Batch number').fill('');
	await expect(main).not.toContainText('Recalled now');
});
