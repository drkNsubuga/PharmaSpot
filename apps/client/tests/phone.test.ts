/** Selling with one hand. Runs on the phone project only. */
import AxeBuilder from '@axe-core/playwright';
import { test, expect } from './till.ts';

test.skip(({ viewport }) => (viewport?.width ?? 0) > 700, 'phones only');

test('a sale on a phone takes five taps', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	const bar = page.getByTestId('bar-total');
	await expect(bar, 'the total is on the screen without scrolling').toBeInViewport();
	await expect(bar).toContainText('1,000');
	await till.press(/View sale/);
	await expect(till.button('Take payment')).toBeInViewport();
	const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag22aa']).analyze();
	expect(violations.map((v) => v.id)).toEqual([]);
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	expect(till.actions).toBe(5);
	await till.press('Start next sale');
	await expect(page.getByRole('button', { name: /Paracetamol/ })).toBeInViewport();
	await expect(bar).toHaveCount(0);
});

test('a held sale can be found again on a phone', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await till.press(/View sale/);
	await till.press('Hold sale');
	await expect(page.getByRole('main')).toBeVisible();
	await till.press(/Resume held/);
	await expect(page.getByTestId('bar-total')).toContainText('1,000');
	await till.press(/View sale/);
	await till.press('Back to products');
	await expect(till.button('Take payment')).toBeHidden();
});
