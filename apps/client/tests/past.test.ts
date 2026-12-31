/** Looking back: what was sold, counted, received and changed. Reading must be easy, and must change nothing. */
import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { test, expect, type Till } from './till.ts';

/** Nine days of sales until 29 December, each with a cash-up. Today is Wednesday 30 December 2026. */
const busy = async (till: Till, lang = 'en') => {
	(till as { shop: string }).shop = `busy-${till.shop}`;
	await till.open('/more/past', lang);
	await till.page.locator('dialog[open] input').pressSequentially('2468');
};
const accessible = async (page: Page, where: string, lang = 'en') => {
	await page.waitForTimeout(250);
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
	const made_up = lang.startsWith('x-') ? ['html-lang-valid'] : [];
	expect(violations.filter((v) => !made_up.includes(v.id)).map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`), where).toEqual([]);
	const wide = () => [...document.querySelectorAll<HTMLElement>('main, main *, aside, aside *')].filter((e) => e.checkVisibility() && e.getBoundingClientRect().right > innerWidth + 1).map((e) => e.textContent!.trim().slice(0, 40));
	expect(await page.evaluate(wide), `${where}: no sideways scrolling`).toEqual([]);
};
const number = (text: string) => Number(text.replace(/[^\d−]/g, '').replace('−', '-'));

test('the owner looks back at sales, opens one, and prints a copy', async ({ till, page }) => {
	await page.addInitScript(() => (window.print = () => document.body.setAttribute('data-printed', '1')));
	await till.open();
	await till.press(/Paracetamol/);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	const [sold] = await till.core('receipts', { query: '' });
	await till.core('owner_unlock', { pin: '2468' });
	await till.core('refund', { input: { sale_id: sold.id, reason: 'damaged', to_shelf: false, lines: [{ line_id: sold.lines[0].id, qty: 1 }] } });
	await till.core('owner_lock');

	await till.click(page.getByRole('link', { name: 'More', exact: true }));
	await till.click(page.getByRole('link', { name: /History/ }));
	await till.pin();
	const main = page.getByRole('main');
	const sums = main.getByRole('region', { name: /Wednesday/ });
	await expect(sums).toContainText(/Before discounts.*1,000/);
	await expect(sums).toContainText(/Refunds.*−UGX\s1,000/);
	await expect(sums).toContainText('A refund counts on the day the money went back');
	const rows = main.getByRole('list', { name: 'Sales' }).getByRole('button');
	await expect(rows).toHaveCount(2);
	await expect(rows.first()).toContainText('Refund');
	await till.click(rows.last());
	const side = page.getByRole('complementary');
	await expect(side).toContainText('T1-000001');
	await expect(side).toContainText(/Batch .?P63 05\/2028/);
	await expect(side).toContainText(/Damaged · Set aside, do not sell/);
	await till.press('Print a copy');
	await expect(page.locator('body')).toHaveAttribute('data-printed', '1');
	await expect(page.locator('.paper')).toContainText('COPY');
	await expect(page.locator('.paper')).toContainText('T1-000001');

	// Staff print an old receipt too, and that is a copy as well. The receipt of a new sale is not.
	await till.open('/refund');
	await till.click(main.getByRole('button', { name: /T1-000001/ }));
	await till.press('Print receipt');
	await expect(page.locator('.paper')).toContainText('COPY');
	await till.open();
	await till.press(/Paracetamol/);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await till.press('Print receipt');
	await expect(page.locator('.paper')).toContainText('T1-000002');
	await expect(page.locator('.paper')).not.toContainText('COPY');
});

test('a period adds up, also when the list is longer than a page', async ({ till, page }) => {
	await busy(till);
	const main = page.getByRole('main');
	await expect(main).toContainText('Nothing was sold on these days');
	await till.press('Yesterday');
	const rows = main.getByRole('list', { name: 'Sales' }).getByRole('button');
	const amounts = async () => (await rows.locator('b.tabular-nums').allInnerTexts()).map(number).reduce((a, b) => a + b, 0);
	await expect(rows.first()).toBeVisible();
	const yesterday = await rows.count();
	await till.press('This month');
	await expect(main.getByRole('heading', { level: 2 })).toContainText(/1 December 2026 to Wednesday/);
	await expect(rows).toHaveCount(50);
	await page.getByRole('button', { name: 'Show more' }).dblclick(); // an impatient person
	await expect(rows).toHaveCount(100);
	while (await till.button('Show more').isVisible()) {
		const before = await rows.count();
		await till.press('Show more');
		await expect.poll(() => rows.count()).toBeGreaterThan(before);
	}
	const total = await main.locator('dd.text-xl').innerText();
	expect(await amounts()).toBe(number(total));

	await till.press('Choose dates');
	await expect(page.getByLabel('First day')).toHaveValue('2026-12-01');
	await page.getByLabel('First day').fill('2026-12-29');
	await page.getByLabel('Last day').fill('2026-12-28');
	await till.press('Show');
	await expect(main.getByRole('alert')).toContainText('The first day cannot come after the last');
	await page.getByLabel('Last day').fill('2026-12-29');
	await till.press('Show');
	await expect(rows).toHaveCount(yesterday);
	await expect(main.getByRole('alert')).toHaveCount(0);
	await page.getByLabel('Last day').fill('');
	await till.press('Show');
	await expect(main.getByRole('alert')).toContainText('Choose two dates');
});

test('old cash-ups, deliveries and changes can be read', async ({ till, page }) => {
	await busy(till);
	await till.core('cash_move', { input: { id: crypto.randomUUID(), kind: 'expense', amount: 700, note: 'Soap' } });
	await till.core('day_close', { counted: 0, leave: 0, note: '' }); // refused: the drawer is short and nobody says why
	const { expected } = await till.core('cash_check');
	expect(expected).toBe(-700);
	const main = page.getByRole('main');
	const side = page.getByRole('complementary');
	await till.press('Cash-ups');
	await expect(main.getByRole('listitem')).toHaveCount(9);
	await till.click(main.getByRole('listitem').first().getByRole('button'));
	await expect(side).toContainText('Exactly right');
	await expect(side).toContainText(/Left in the drawer.*UGX\s0/);
	await accessible(page, 'cash-up');

	await till.press('Deliveries');
	await expect(side, 'what was open closes').toHaveCount(0);
	await till.click(main.getByRole('button', { name: /Opening stock/ }));
	await expect(side).toContainText('Approved on Friday');
	await expect(side).toContainText(/340.? × strip/);
	await expect(side).toContainText(/Batch .?P63.?, Expires .?05\/2028/);
	await accessible(page, 'delivery');

	await till.press('Changes');
	await expect(main).toContainText('It does not know who did it');
	const list = main.getByRole('list', { name: 'Changes' });
	await expect(list).toContainText(/Money in or out: Bought something, .*−UGX\s700/);
	await expect(list).toContainText('Soap');
	await expect(list).toContainText('Day closed. Exactly right.');
	await expect(list).toContainText(/Product added: .*Paracetamol/);
	await till.press('Stock');
	await expect(list).toContainText(/Delivery approved: .*Opening stock/);
	await expect(list).not.toContainText('Day closed');
	await accessible(page, 'changes');
	await expect(main.getByRole('textbox')).toHaveCount(0);
});

test('a shop with VAT sees it for every period and sale', async ({ till, page }) => {
	await till.open('/more/past');
	await till.pin();
	const main = page.getByRole('main');
	await expect(main).toContainText('Before discounts');
	await expect(main, 'other shops never see it').not.toContainText('VAT');
	const { shop } = await till.core('status');
	await till.core('save_shop', { shop: { ...shop, vat_rate: 1000 } });
	const [p] = await till.core('search', { query: 'paracetamol', limit: 1 });
	await till.core('products_vat', { ids: [p.id], vat: true });
	await till.core('sale_complete', { id: crypto.randomUUID(), cart: { lines: [{ product_id: p.id, unit: 1, qty: 11 }], percent: 0, amount: 0 }, pay: { method: 'cash', given: 11000, reference: '' } });
	await page.reload();
	await expect(main).toContainText(/VAT in these sales, after refunds.*UGX\s1,000/);
	await till.click(main.getByRole('list', { name: 'Sales' }).getByRole('button'));
	await expect(page.getByRole('complementary')).toContainText(/VAT.*UGX\s1,000/);
	await accessible(page, 'VAT');
	await till.core('save_shop', { shop: { ...shop, vat_rate: 0 } });
	await till.press('Changes');
	const list = main.getByRole('list', { name: 'Changes' });
	await expect(list).toContainText('VAT turned off');
	await expect(list).toContainText(/VAT rate changed to .?10\.00%/);
	await expect(list).toContainText(/Now with VAT: .?Paracetamol/);
});

test('without the PIN there is nothing to see, and the page can be locked', async ({ till, page }) => {
	await till.open('/more/past');
	await page.getByRole('dialog').getByRole('button', { name: 'Back' }).click();
	await expect(page).toHaveURL(/\/more$/);
	await till.click(page.getByRole('link', { name: /History/ }));
	await till.pin();
	await expect(page.getByRole('main')).toContainText('Before discounts');
	await till.press('Lock now');
	await expect(page).toHaveURL(/\/$|\/\?/);
	expect(await till.core('past_totals', { period: 'today', from: '', to: '' })).toMatchObject({ code: 'owner_needed' });
});

for (const lang of ['en', 'ar', 'fr', 'x-long'])
	test(`every part fits on a phone in ${lang}`, async ({ till, page }) => {
		test.slow();
		await page.setViewportSize({ width: 360, height: 740 });
		await busy(till, lang);
		const main = page.locator('main');
		const parts = main.getByRole('group').first().getByRole('button');
		const cut = () =>
			page.evaluate(() =>
				[...document.querySelectorAll<HTMLElement>('button *, .card *, aside *')]
					.filter((e) => {
						const [box, own] = [e.closest('button, .card, aside')!.getBoundingClientRect(), e.getBoundingClientRect()];
						return e.checkVisibility() && own.width && (own.right > box.right + 1 || own.left < box.left - 1);
					})
					.map((e) => e.textContent!.trim().slice(0, 40))
			);
		await main.getByRole('group').nth(1).getByRole('button').nth(1).click(); // yesterday
		for (let n = 0; n < 4; n++) {
			if (n) await parts.nth(n).click();
			await expect(main.locator('li').first()).toBeVisible();
			await accessible(page, `part ${n}`, lang);
			expect(await cut(), `part ${n}`).toEqual([]);
			if (n === 3) break;
			await main.locator('li button').first().click();
			const side = page.locator('aside');
			await expect(side).toBeVisible();
			await accessible(page, `part ${n}, open`, lang);
			expect(await cut(), `part ${n}, open`).toEqual([]);
			await side.getByRole('button').first().click();
			await expect(side).toHaveCount(0);
		}
	});
