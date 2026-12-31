/** One sale paid in two ways: a quiet extra choice, clear on paper, and the money goes back as the person chooses. */
import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { test, expect, type Till } from './till.ts';

const accessible = async (page: Page, where: string) => {
	await page.waitForTimeout(250);
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
	expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`), where).toEqual([]);
};
/** Everything in the side that sticks out of its button or of the screen. */
const cut = (page: Page) =>
	page.evaluate(() =>
		[...document.querySelectorAll<HTMLElement>('aside *')]
			.filter((e) => {
				const [box, own] = [(e.parentElement!.closest('button, aside') ?? document.body).getBoundingClientRect(), e.getBoundingClientRect()];
				return e.checkVisibility() && own.width && (own.right > box.right + 1 || own.left < box.left - 1);
			})
			.map((e) => e.textContent!.trim().slice(0, 40))
	);
const change = (till: Till) => till.page.getByTestId('change');
const box = (till: Till, name: string) => till.cart().getByRole('textbox', { name });
/** A sale of 12,000: 7,000 in cash and 5,000 by mobile money, unless said otherwise. */
const sold = async (till: Till, second = { method: 'mobile', amount: 5000, reference: 'MP24817735' }) => {
	const [p] = await till.core('search', { query: 'artemether', limit: 1 });
	return till.core('sale_complete', { id: crypto.randomUUID(), cart: { lines: [{ product_id: p.id, unit: 0, qty: 1 }], percent: 0, amount: 0 }, pay: { method: 'cash', given: 12_000 - second.amount, reference: '', part: second } });
};

test('the cash is not enough, so mobile money pays the rest', async ({ till, page }) => {
	test.slow();
	await page.addInitScript(() => (window.print = () => {}));
	await till.open();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.type('7000');
	await expect(till.cart()).toContainText('Still to pay');
	await till.press('Pay in two ways');
	await expect(box(till, 'Cash').first(), 'what was typed stays').toHaveValue('7,000');
	await expect(box(till, 'Mobile money'), 'and the app works out the rest').toHaveValue('5,000');
	await expect(till.button(/^Money received/)).toBeDisabled();
	await accessible(page, 'two ways');
	await till.type('mp24817735'); // the cursor is already there
	await till.key('Enter');
	await expect(till.cart()).toContainText('No change to give');
	await expect(till.cart()).toContainText(/Cash.*7,000.*Mobile money.*5,000/);
	const [r] = await till.core('receipts', { query: '' });
	expect(r.paid.map((p: { method: string; amount: number }) => [p.method, p.amount])).toEqual([['cash', 7000], ['mobile', 5000]]);

	await till.press('Print receipt');
	await page.emulateMedia({ media: 'print' });
	const paper = page.getByRole('region', { name: 'Receipt' });
	await expect(paper).toContainText(/Cash.*7,000.*Mobile money.*5,000.*Transaction ID.*mp24817735/i);
	await expect(paper).not.toContainText('COPY');
});

test('a note for the cash part gives change, and either amount can be typed', async ({ till }) => {
	await till.open();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.press('Pay in two ways');
	await expect(box(till, 'Cash').first()).toBeFocused();
	await box(till, 'Mobile money').fill('4500');
	await expect(box(till, 'Cash').first()).toHaveValue('7,500');
	await box(till, 'Transaction ID').fill('MP24817735');
	await expect(till.button(/^Money received/), 'an empty box is the exact cash').toBeEnabled();
	const received = box(till, 'Cash received');
	await received.fill('5000');
	await expect(till.cart()).toContainText('Still to pay');
	await expect(change(till)).toContainText('2,500');
	await expect(till.button(/^Money received/)).toBeDisabled();
	await received.fill('10000.50');
	await expect(till.button(/^Money received/), 'unclear amounts are refused').toBeDisabled();
	await received.fill('10000');
	await expect(change(till)).toContainText('2,500');
	await till.button(/^Money received/).evaluate((b: HTMLButtonElement) => (b.click(), b.click()));
	await expect(till.cart()).toContainText('Give change');
	await expect(till.cart()).toContainText('2,500');
	expect(await till.core('receipts', { query: '' }), 'a double click charges once').toHaveLength(1);
});

test('impossible parts are refused, and going back to one way starts again', async ({ till }) => {
	await till.open();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.press('Card');
	await till.press('Pay in two ways');
	await expect(till.button('Cash + Card')).toHaveAttribute('aria-pressed', 'true');
	const done = till.button(/^Complete sale/);
	await expect(done).toBeDisabled();
	for (const typed of ['0', '12000', '99999', '10.5']) {
		await box(till, 'Card').fill(typed);
		await expect(done, typed).toBeDisabled();
		await expect(box(till, 'Cash').first(), 'nothing is guessed').toHaveValue('');
		await expect(till.cart().getByRole('alert')).toContainText('more than 0 and less than');
	}
	await box(till, 'Card').fill('11999');
	await expect(box(till, 'Cash').first()).toHaveValue('1');
	await expect(done).toBeEnabled();
	await till.press('Mobile money + Card');
	await expect(box(till, 'Card'), 'the cash part is not taken for mobile money').toHaveValue('');
	await expect(till.cart()).not.toContainText('Cash received');
	await till.press('Pay in one way');
	await expect(till.button('Mobile money')).toHaveAttribute('aria-pressed', 'true');
	await till.press('Cash');
	await till.press('Exact');
	await done.click();
	await expect(till.cart()).toContainText('Sale complete');
	expect((await till.core('receipts', { query: '' }))[0].paid).toHaveLength(1);
});

test('the person chooses how the money goes back', async ({ till, page }) => {
	await till.open();
	const sale = await sold(till);
	await till.open(`/refund?find=${sale.number}`);
	await expect(page.getByRole('main')).toContainText('Cash + Mobile money');
	const side = page.getByRole('complementary');
	await expect(side).not.toContainText('How does the money go back?');
	await till.press(/^One more/);
	await till.press('Wrong item');
	await expect(side).toContainText('How does the money go back?');
	const [cash, mobile] = [side.getByRole('textbox', { name: 'Cash' }), side.getByRole('textbox', { name: 'Mobile money' })];
	await expect(cash).toHaveValue('7,000');
	await expect(mobile).toHaveValue('5,000');
	await accessible(page, 'the ways of a refund');
	for (const typed of ['8000', '6000', '', '12000']) {
		await cash.fill(typed);
		await expect(till.button(/^Refund UGX|^Refund .?UGX/), `${typed}: only 7,000 and 5,000 are possible`).toBeDisabled();
	}
	await expect(side.getByRole('alert')).toContainText('no more can go back than was paid in that way');
	await cash.fill('7000');
	await till.press(/^Refund .?UGX/);
	await till.pin();
	await expect(side).toContainText(/Give back in cash.*7,000/);
	await expect(side).toContainText(/Send back by Mobile money.*5,000/);
	await accessible(page, 'a finished refund');
	await till.core('owner_unlock', { pin: '2468' });
	expect((await till.core('cash_check')).expected).toBe(0);
});

test('a part that comes back can go by either way, and History shows it once', async ({ till, page }) => {
	await till.open();
	const [p] = await till.core('search', { query: 'paracetamol', limit: 1 });
	await till.core('sale_complete', { id: crypto.randomUUID(), cart: { lines: [{ product_id: p.id, unit: 1, qty: 5 }], percent: 0, amount: 0 }, pay: { method: 'cash', given: 3000, reference: '', part: { method: 'mobile', amount: 2000, reference: 'MP24817735' } } });
	await till.open('/refund?find=T1-000001');
	const side = page.getByRole('complementary');
	await till.press(/^One more/);
	await till.press(/^One more/);
	await till.press('Changed mind');
	const [cash, mobile] = [side.getByRole('textbox', { name: 'Cash' }), side.getByRole('textbox', { name: 'Mobile money' })];
	await expect(cash, 'one way is enough').toHaveValue('2,000');
	await expect(mobile).toHaveValue('0');
	await mobile.fill('1500');
	await expect(cash).toHaveValue('500');
	await till.press(/^One less/);
	await expect(cash, 'another total, another suggestion').toHaveValue('1,000');
	await till.press(/^One more/);
	await mobile.fill('1500');
	await till.press(/^Refund .?UGX/);
	await till.pin();
	await expect(side).toContainText('Refund recorded');

	await till.core('owner_lock');
	await till.open('/more/past');
	await till.pin();
	const rows = page.getByRole('main').getByRole('list', { name: 'Sales' }).getByRole('button');
	await expect(rows).toHaveCount(2);
	await expect(rows.first()).toContainText(/Refund.*−UGX\s2,000.*Cash \+ Mobile money/);
	await till.click(rows.last());
	await expect(side).toContainText(/Cash.*3,000.*Mobile money.*2,000.*Transaction ID.*MP24817735/);
	await expect(side).toContainText(/Cash .?UGX\s500.? \+ Mobile money .?UGX\s1,500/);
	await accessible(page, 'History');
});

for (const lang of ['en', 'sw', 'fr', 'ar', 'x-long'])
	test(`two ways fit on a phone and on every paper in ${lang}`, async ({ till, page }) => {
		test.slow();
		await page.addInitScript(() => (window.print = () => {}));
		await page.setViewportSize({ width: 360, height: 740 });
		await till.open('/', lang);
		const sale = await sold(till, { method: 'mobile', amount: 5000, reference: 'MP248177350011223344556677' });
		await page.locator('main button').filter({ hasText: 'Artemether' }).first().click();
		await page.locator('main .sticky button').click();
		await page.locator('aside button').last().click();
		await page.locator('aside form button').last().click();
		await expect(page.locator('aside form input')).toHaveCount(4);
		expect(await cut(page), 'paying').toEqual([]);
		await page.locator('aside form input').first().fill('99999999');
		expect(await cut(page), 'paying, with a mistake').toEqual([]);

		await till.open(`/refund?find=${sale.number}`, lang);
		await page.locator('main table button').last().click();
		await expect(page.locator('aside input')).toHaveCount(2);
		expect(await cut(page), 'refund').toEqual([]);

		await till.core('owner_unlock', { pin: '2468' });
		const { shop } = await till.core('status');
		for (const paper of ['58', '80', 'a4']) {
			await till.core('owner_unlock', { pin: '2468' });
			await till.core('save_shop', { shop: { ...shop, receipt: { ...shop.receipt, paper, large_text: true } } });
			await page.emulateMedia({ media: 'screen' });
			await till.open(`/refund?find=${sale.number}`, lang);
			await page.locator('main button').first().click();
			await page.emulateMedia({ media: 'print' });
			// Letters are wider on some computers, and nothing may run off the paper there.
			await page.addStyleTag({ content: '.paper * { font-family: Verdana, "DejaVu Sans", sans-serif !important; }' });
			await page.setViewportSize({ width: 800, height: 740 });
			const paid = page.locator('section.paper');
			await expect(paid).toContainText(/7,000[^]*5,000[^]*MP248177350011223344556677/);
			const out = await paid.evaluate((e) => {
				const edge = e.querySelector('div > div')!.getBoundingClientRect();
				return [...e.querySelectorAll('p, li, span')].filter((x) => x.getBoundingClientRect().right > edge.right + 1 || x.getBoundingClientRect().left < edge.left - 1).map((x) => x.textContent);
			});
			expect(out, paper).toEqual([]);
			await page.setViewportSize({ width: 360, height: 740 });
		}
	});
