/** A pharmacy runs without its owner for days, and survives a stolen computer. */
import { existsSync, mkdtempSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, expect, type Till } from './till.ts';

const sell = async (till: Till, product: RegExp) => {
	await till.click(till.page.getByRole('link', { name: 'Sell', exact: true }));
	await till.press(product);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
};

test('the cashier counts, and the owner closes each day later', async ({ till, page }) => {
	const side = page.getByRole('complementary');
	const count = async (label: RegExp, many: string, note = '') => {
		await till.click(page.getByRole('link', { name: 'More', exact: true }));
		await till.click(page.getByRole('link', { name: /^Cash-up/ }));
		await page.getByLabel(label).fill(many);
		await till.press('The owner is not here');
		if (note) await page.getByLabel(/Something to tell the owner/).fill(note);
		await till.press('Send the count');
		await expect(side).toContainText('Count sent');
	};
	await till.open();
	await sell(till, /Artemether/); // 12,000
	await count(/^How many .*2,000/, '6');
	await expect(page.locator('body'), 'nobody hears whether it is right').not.toContainText(/Exactly right|short|too much/);
	await sell(till, /Artemether/);
	await count(/^How many .*2,000/, '11', 'Gave wrong change'); // 22,000 instead of 24,000

	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await till.pin();
	await expect(page.getByRole('main')).toContainText(/Cash-ups that wait for the owner: .?2/);
	await till.click(page.getByRole('link', { name: 'Compare' }));
	const main = page.getByRole('main');
	await expect(main.getByRole('status').first()).toContainText('Exactly right');
	await till.press('Close this day');
	await expect(main).toContainText('Gave wrong change');
	await expect(main).toContainText('Started with\u2066UGX 12,000');
	await expect(main).toContainText(/UGX\s2,000.? short/i);
	await till.press('Close this day');
	await expect(main).toContainText('Every day is closed');
	await expect(main).toContainText('UGX 22,000');
	const now = await till.core('cash_check');
	expect([now.float_amount, now.expected]).toEqual([22_000, 22_000]);
});

test('an owner who starts a cash-up sees the days that wait first', async ({ till, page }) => {
	await till.open('/more/cash');
	await till.core('cash_send', { id: crypto.randomUUID(), counted: 0, note: '' });
	await page.reload();
	await expect(page.getByRole('main')).toContainText('wait for the owner');
	await till.press('Finish counting');
	await expect(page).toHaveURL(/cash\/waiting/);
	await till.pin();
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Counted while you were away');
});

test('the owner checks prices that staff typed', async ({ till, page }) => {
	await till.open('/stock/product');
	for (const [name, price] of [['Cheap cream', '1'], ['Zinc', '300'], ['Vitamin C', '200']]) {
		await page.getByLabel('Medicine name').fill(name);
		await page.getByLabel('Price of one Tablet').fill(price);
		await till.press('Save product');
		// With the name: the message about the product before it still stands there.
		await expect(page.getByRole('main')).toContainText(new RegExp(`${name}.* is saved`));
	}
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await till.pin();
	const jobs = page.getByRole('region', { name: 'What to do next' }).or(page.getByRole('main')).first();
	await expect(jobs).toContainText(/Added by staff: .?UGX\s1.? per tablet/);
	await till.click(page.getByRole('listitem').filter({ hasText: 'Cheap cream' }).getByRole('link', { name: 'Check' }));
	const side = page.getByRole('complementary');
	await expect(side).toContainText('Cheap cream');
	await till.press('The price is right');
	await expect(till.button('New 2')).toBeVisible();
	await till.press('All prices are right');
	await expect(page.getByRole('main').getByRole('button', { name: /^New/ })).toHaveCount(0);
});

test('any sale on hold comes back, and a sale is emptied in one step', async ({ till, page }) => {
	await till.open();
	for (const p of [/Paracetamol/, /Metformin/, /Salbutamol/]) {
		await till.press(p);
		await expect(till.cart()).toContainText(p);
		await till.press('Hold sale');
		await expect(till.cart()).toContainText('Ready for the next customer');
	}
	await till.press('Resume held (3)');
	const cart = till.cart();
	await expect(cart.getByRole('listitem')).toHaveCount(3);
	await till.click(cart.getByRole('button', { name: /^Remove .*Metformin/ }));
	await expect(cart.getByRole('listitem')).toHaveCount(2);
	await till.click(cart.getByRole('button', { name: /Paracetamol.*UGX 1,000/ }));
	await expect(cart).toContainText('Paracetamol');
	await expect(till.total()).toContainText('1,000');
	await till.press(/Artemether/);
	await expect(till.total()).toContainText('13,000');

	await till.press('Empty the sale');
	await expect(cart).toContainText('Ready for the next customer');
	await till.press('Undo');
	await expect(till.total()).toContainText('13,000');
	await till.press('Empty the sale');
	await till.press('Resume held (1)');
	await expect(cart, 'the only one comes back at once').toContainText('Salbutamol');
});

test('the time zone follows the country and can be changed', async ({ till, page }) => {
	await till.open('/more/settings');
	await till.pin();
	const [country, zone] = [page.getByRole('combobox', { name: 'Country' }), page.getByRole('combobox', { name: 'Time zone' })];
	await expect(zone).toHaveValue('Africa/Kampala');
	await country.selectOption({ label: 'Ghana' });
	await expect(zone).toHaveValue('Africa/Accra');
	await country.selectOption({ label: 'Congo - Kinshasa' });
	await zone.selectOption('Africa/Lubumbashi');
	await expect(page.getByRole('main')).toContainText(/It is .*\d\d:\d\d.* there now/);
	await till.press('Save');
	await expect(page.getByRole('main')).toContainText('Saved.');
	expect((await till.core('status')).shop.time_zone).toBe('Africa/Lubumbashi');
});

test('every copy also goes to a USB stick, and a missing stick is said', async ({ till, page }) => {
	const stick = mkdtempSync(join(tmpdir(), 'stick-'));
	await page.addInitScript(([shop, folder]) => {
		Object.assign(window, {
			__TAURI_INTERNALS__: {
				async invoke(command: string, args: object) {
					if (command === 'pick_folder') return folder;
					const reply = await fetch('/call', { method: 'POST', headers: { 'x-shop': shop }, body: JSON.stringify(args) });
					const body = await reply.json();
					if (!reply.ok) throw body;
					return body;
				}
			}
		});
	}, [till.shop, stick]);
	try {
		await till.open('/reports');
		await till.pin();
		await till.click(page.getByRole('listitem').filter({ hasText: 'Keep a copy outside' }).getByRole('link'));
		await till.press('Choose a folder');
		const main = page.getByRole('main');
		await expect(main).toContainText('The last copy went there on');
		const own = join(stick, 'PharmaSpot, Sunrise Pharmacy');
		expect(readdirSync(own)).toHaveLength(1);
		await page.waitForTimeout(1100); // names go by the second
		await till.press('Make a copy now');
		await expect(main).toContainText('made and checked');
		expect(readdirSync(own)).toHaveLength(2);

		renameSync(stick, `${stick}-away`);
		await page.reload();
		await expect(main).toContainText('This folder is not there now');
		renameSync(`${stick}-away`, stick);
		await till.press('No longer copy there');
		await expect(main).toContainText('Choose a USB stick');
	} finally {
		for (const f of [stick, `${stick}-away`]) if (existsSync(f)) rmSync(f, { recursive: true });
	}
});
