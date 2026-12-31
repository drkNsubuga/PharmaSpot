/** Money that leaves or enters the drawer without a sale. Without this, every expense looks like missing money. */
import { test, expect, type Till } from './till.ts';

const write = async (till: Till, reason: string, amount: string, note = '') => {
	await till.press(reason);
	await till.page.getByLabel('Amount').fill(amount);
	if (note) await till.page.locator('form input').last().fill(note);
	await till.press('Write it down');
	await expect(till.page.getByRole('status').filter({ hasText: 'Written down' })).toContainText(reason);
};

test('a cashier writes down an expense alone, and a mistake stays visible', async ({ till, page }) => {
	await till.open('/more');
	await till.click(page.getByRole('link', { name: /Money in and out/ }));
	const list = page.getByRole('complementary');
	await expect(list).toContainText('Nothing yet');
	await till.press('Bought something');
	await page.getByLabel('Amount').fill('3000');
	await expect(till.button('Write it down'), 'an expense needs a word').toBeDisabled();
	await page.getByLabel('What was bought?').fill('Soap');
	await till.press('Write it down');
	await expect(list).toContainText('Soap');
	await expect(list).toContainText('−USh 3,000');
	await expect(page.getByRole('dialog'), 'no PIN').toHaveCount(0);

	await write(till, 'Paid a supplier', '50000');
	await till.click(list.getByRole('button', { name: /Undo.*supplier/ }));
	await expect(list).toContainText('Undone');
	await expect(list.getByRole('button', { name: /^Undo/ })).toHaveCount(1);
	await till.press('Money in');
	await write(till, 'Change brought in', '20000');
	const moves = await till.core('cash_moves');
	expect(moves.map((m: { amount: number }) => m.amount)).toEqual([20000, -50000, -3000]);
});

test('a forgotten expense explains the drawer, and the counting is not lost', async ({ till, page }) => {
	await till.open();
	await till.press(/Artemether/); // 12,000
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.click(page.getByRole('link', { name: 'More', exact: true }));
	await till.click(page.getByRole('link', { name: /Cash-up/ }));
	await page.getByLabel(/^How many .*5,000/).fill('2');
	await till.press('Finish counting');
	await till.pin();
	const side = page.getByRole('complementary');
	await expect(side).toContainText(/2,000/);
	await expect(till.button('Close the day')).toBeDisabled();
	await till.click(side.getByRole('link', { name: 'Write it down first' }));
	await write(till, 'Bought something', '2000', 'Lunch');
	await page.goBack();
	await expect(page.getByLabel(/^How many .*5,000/), 'counted once is enough').toHaveValue('2');
	await till.press('Finish counting');
	await expect(side).toContainText('Money out');
	await expect(side).toContainText('Lunch');
	await expect(side.getByRole('status')).toContainText(/right/i);
	await till.press('Close the day');
	await expect(side).toContainText('Day closed');
	expect(await till.core('cash_moves')).toEqual([]);
	await till.click(page.getByRole('link', { name: 'Reports', exact: true }));
	await expect(page.getByRole('main')).toContainText(/2,000.? was paid from the drawer today/);
});

test('every licence can be read without internet', async ({ till, page }) => {
	await till.open('/more/help');
	await expect(page.getByRole('main')).toContainText(/developed and maintained by .?Patterns Digital Limited/);
	await till.click(page.getByRole('link', { name: 'Licences' }));
	const own = page.getByRole('main').getByRole('button').first();
	await expect(own).toContainText('PharmaSpot');
	await expect(own).toContainText('AGPL-3.0');
	await till.click(own);
	await expect(page.getByRole('main')).toContainText('GNU AFFERO GENERAL PUBLIC LICENSE');
	const all = await page.getByRole('main').innerText();
	for (const part of ['tauri', 'svelte', 'rusqlite', 'SQLite', 'tailwindcss', 'WebView2']) expect(all, part).toContain(part);
});
