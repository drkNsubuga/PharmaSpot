/** The real languages on every page. The made-up ones in layout.test.ts find layout mistakes; these find forgotten texts. */
import { test, expect, type Till } from './till.ts';

const PAGES = ['/', '/stock', '/stock/product', '/stock/count', '/receive', '/refund', '/reports', '/more', '/more/cash', '/more/settings', '/more/receipt', '/more/backup', '/more/move', '/more/help', '/more/help/licences', '/more/drawer', '/more/cash/waiting', '/more/recall', '/more/past', '/more/vat', '/more/many', '/more/spreadsheets'];
const OWNER = ['/reports', '/more/settings', '/more/receipt', '/more/cash/waiting', '/more/past', '/more/vat', '/more/many'];

/**
 * Names, codes and amounts stand between two invisible marks (see `ltr`). In Arabic, any other Latin word on the
 * screen is a text that nobody translated.
 */
const forgotten = (till: Till) =>
	till.page.evaluate(() => {
		const known = ['PharmaSpot', 'File', 'Backup', 'JPEG', 'PNG', 'USB', 'TIN', 'mm', 'x', 'A', 'Kiswahili', 'English', 'Français', 'Enter', 'F', 'Sunrise', 'Pharmacy', 'GitHub', 'OneDrive', 'Excel', 'xlsx', 'csv'];
		const out: string[] = [];
		const check = (raw: string) => {
			const text = raw.replace(/\u2066[^\u2069]*\u2069/g, ' ');
			for (const word of text.match(/[A-Za-zÀ-ÿ]+/g) ?? []) if (!known.includes(word)) out.push(`${word} in “${raw.trim().slice(0, 60)}”`);
		};
		check(document.title);
		for (const e of document.querySelectorAll('[aria-label], [placeholder], [title], img[alt]')) for (const a of ['aria-label', 'placeholder', 'title', 'alt']) check(e.getAttribute(a) ?? '');
		const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
		for (let n; (n = walk.nextNode()); ) {
			const box = n.parentElement!;
			if (!box.checkVisibility() || box.closest('script, style, option, dialog:not([open])')) continue;
			check(n.textContent!);
		}
		return [...new Set(out)];
	});

for (const path of PAGES)
	test(`${path} is completely Arabic`, async ({ till, page }) => {
		(till as { shop: string }).shop = `busy-${till.shop}`;
		await till.open(path, 'ar');
		if (OWNER.includes(path)) await page.locator('dialog input').pressSequentially('2468');
		await expect(page.locator('main h1')).toBeAttached();
		await page.waitForLoadState('networkidle'); // the products too, not only the empty page
		await page.waitForTimeout(300);
		expect(await forgotten(till)).toEqual([]);
	});

for (const lang of ['sw', 'fr', 'ar'])
	test(`every page fits in ${lang}`, async ({ till, page }) => {
		test.slow();
		(till as { shop: string }).shop = `busy-${till.shop}`; // has tiles with labels
		for (const path of PAGES) {
			await till.open(path, lang);
			if (OWNER.includes(path)) await page.locator('dialog[open] input').pressSequentially('2468', { timeout: 3000 }).catch(() => {});
			await page.waitForTimeout(200);
			const wide = await page.evaluate(() => {
				const cut = [...document.querySelectorAll<HTMLElement>('button, a, h1, h2, dt')].filter((e) => e.checkVisibility() && !e.closest('nav, .sr-only') && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline').map((e) => e.textContent!.trim().slice(0, 40));
				// Anything that sticks out of the card or button it belongs to.
				for (const e of document.querySelectorAll<HTMLElement>('button *, .card *, aside *')) {
					const [box, own] = [e.closest('button, .card, aside')!.getBoundingClientRect(), e.getBoundingClientRect()];
					if (e.checkVisibility() && own.width && (own.right > box.right + 1 || own.left < box.left - 1)) cut.push(`out: ${e.textContent!.trim().slice(0, 40)}`);
				}
				return [document.documentElement.scrollWidth - document.documentElement.clientWidth, ...cut];
			});
			expect(wide, `${path} in ${lang}`).toEqual([0]);
		}
	});

test('a cashier chooses a language, sells, and the choice stays', async ({ till, page }) => {
	await till.open('/more', '');
	await till.press('Français');
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Plus');
	await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
	await till.click(page.getByRole('link', { name: 'Vendre', exact: true }));
	await expect(till.cart()).toBeVisible();
	await till.scan('8901004');
	await expect(till.cart()).toContainText('Plaquette');
	await expect(page.getByRole('main'), 'one month, in the right form').toContainText('Expire dans 1 mois');
	await till.press('Encaisser');
	await till.press('Exact');
	await till.press('Terminer la vente');
	await expect(till.cart()).toContainText('Vente terminée');
	await page.reload();
	await expect(page.getByRole('link', { name: 'Vendre', exact: true })).toBeVisible();
	await till.click(page.getByRole('link', { name: 'Plus', exact: true }));
	await till.press('العربية');
	await expect(page.locator('html')).toHaveAttribute('dir', 'rtl');
	await till.press('Kiswahili');
	await expect(page.locator('html')).toHaveAttribute('dir', 'ltr');
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Zaidi');
});

test('a new shop starts in the language of the computer', async ({ browser }) => {
	const context = await browser.newContext({ locale: 'sw-TZ', baseURL: 'http://127.0.0.1:4174' });
	const page = await context.newPage();
	await page.goto(`/?shop=new-language-${Date.now()}`);
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Tuambie kuhusu duka lako');
	await page.getByRole('button', { name: 'English' }).click();
	await expect(page.getByRole('heading', { level: 1 })).toContainText('Tell us about your shop');
	await context.close();
});
