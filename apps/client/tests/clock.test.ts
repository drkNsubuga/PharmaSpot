/** A computer that forgets the date must not stop the pharmacy, and must not sell expired medicine. */
import AxeBuilder from '@axe-core/playwright';
import { test, expect, type Till } from './till.ts';

/** Moves the computer's clock, counted in days from the normal test day. */
const clock = (till: Till, days: number) => till.page.request.post('/clock', { headers: { 'x-shop': till.shop }, data: { days } });

test('with a date in the past selling goes on under a warning, which leaves by itself', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await clock(till, -2500);
	await page.evaluate(() => window.dispatchEvent(new Event('focus')));
	const warning = page.getByRole('alert').filter({ hasText: 'The date on this computer is wrong' });
	await expect(warning).toContainText('2020');
	await expect(till.cart(), 'the open sale stays').toContainText('Paracetamol');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	const [receipt] = await till.core('receipts', { query: '' });
	expect(new Date(receipt.at).toISOString(), 'the receipt has the real day').toContain('2026-12-30');

	await till.press('Correct the date');
	const help = page.getByRole('dialog', { name: 'Correct the date of this computer' });
	await expect(help).toContainText('battery');
	await expect(help.getByRole('button', { name: /The date is right/ }), 'nobody can confirm an impossible date').toHaveCount(0);
	await clock(till, 0);
	await expect(warning).toHaveCount(0);
	await expect(help).toHaveCount(0);
});

test('a date far ahead is a question before anything else', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await clock(till, 300);
	await till.press(/^One more/); // the first command after the jump
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Is this date right?');
	await expect(page.getByRole('navigation')).toHaveCount(0);
	await clock(till, 0);
	await expect(till.cart(), 'corrected: the sale is still there').toContainText('Paracetamol');
	till.expected.push('clock_ahead');

	await clock(till, 300);
	await page.evaluate(() => window.dispatchEvent(new Event('focus')));
	await till.press('Yes, the date is right');
	await expect(till.cart()).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Is this date right?' })).toHaveCount(0);
});

test('only the owner can go back to an earlier date', async ({ till, page }) => {
	await till.open();
	await clock(till, 300);
	await till.core('clock_right');
	await clock(till, 1);
	await page.evaluate(() => window.dispatchEvent(new Event('focus')));
	await till.press('Correct the date');
	await till.press('The date is right (owner)');
	await till.pin();
	await expect(page.getByText('The date on this computer is wrong')).toHaveCount(0);
	expect((await till.core('status')).clock).toBeNull();
});

for (const width of [1366, 380])
	for (const lang of ['en', 'sw', 'fr', 'ar'])
		test(`both messages fit in ${lang} at ${width}`, async ({ till, page }) => {
			await page.setViewportSize({ width, height: 768 });
			await till.open('/', lang);
			for (const days of [-2500, 300]) {
				await clock(till, days);
				await page.evaluate(() => window.dispatchEvent(new Event('focus')));
				if (days < 0) await expect(page.getByRole('alert')).toBeVisible();
				else await expect(page.locator('main p')).toHaveCount(2);
				const cut = await page.evaluate(() => [
					document.documentElement.scrollWidth - document.documentElement.clientWidth,
					...[...document.querySelectorAll('main, [role=alert], button')].filter((e) => e.checkVisibility() && e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent!.trim().slice(0, 40))
				]);
				expect(cut).toEqual([0]);
				const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
				expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`)).toEqual([]);
			}
		});

test('a date that jumps while a page is loading still ends in the question', async ({ till, page }) => {
	let jumped = false;
	await page.route('**/call', async (route) => {
		if (!jumped && route.request().postDataJSON().name !== 'status') {
			jumped = true;
			await clock(till, 300);
		}
		await route.continue();
	});
	await till.open();
	await expect(page.getByRole('heading', { level: 1 })).toHaveText('Is this date right?');
	await till.press('Yes, the date is right');
	await expect(till.button(/Paracetamol/), 'the page loads after the answer').toBeVisible();
});
