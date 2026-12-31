/** Every page, on a laptop and a phone: accessible, not broken by long or mirrored text, nothing too small to tap. */
import AxeBuilder from '@axe-core/playwright';
import { test, expect } from './till.ts';

const PAGES = ['/', '/stock', '/stock/product', '/stock/count', '/receive', '/refund', '/reports', '/more', '/more/cash', '/more/backup', '/more/settings'];
const OWNER = ['/reports', '/more/settings'];

test('setting up a shop starts without an error', async ({ till, page }) => {
	(till as { shop: string }).shop = `new-${till.shop}`;
	await till.open();
	await expect(page.locator('main h1')).toContainText('your shop');
	await expect(page.getByRole('alert').filter({ hasText: /./ })).toHaveCount(0);
	const { violations } = await new AxeBuilder({ page }).analyze();
	expect(violations.map((v) => v.id)).toEqual([]);
});

for (const path of PAGES)
	for (const lang of ['en', 'x-long', 'x-rtl'])
		test(`${path} in ${lang}`, async ({ till, page }) => {
			await till.open(path, lang);
			if (OWNER.includes(path)) await page.locator('dialog input').pressSequentially('2468');
			await expect(page.locator('main h1')).toBeAttached();
			await page.waitForTimeout(250);

			const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
			expect(wide, 'no sideways scrolling').toBeLessThanOrEqual(0);

			const small = await page.evaluate(() =>
				[...document.querySelectorAll('button, a, input')]
					.filter((e) => e.checkVisibility() && !e.closest('.sr-only'))
					.map((e) => ({ box: (e.closest('label') ?? e).getBoundingClientRect(), name: e.textContent?.trim() || e.getAttribute('aria-label') }))
					.filter(({ box }) => box.width < 40 || box.height < 40)
					.map(({ box, name }) => `${name} ${Math.round(box.width)}×${Math.round(box.height)}`)
			);
			expect(small, 'targets of at least 40 px').toEqual([]);

			if (lang === 'en') {
				const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa']).analyze();
				expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(', ')}`)).toEqual([]);
			}
		});
