/**
 * Measures that settled a design choice. If one fails, the choice needs another look.
 * They count work and time. They cannot show what confuses people: only watching cashiers can.
 */
import { test, expect, type Till } from './till.ts';

/** Keys, clicks and scans that a finished job takes. */
async function count(till: Till, job: () => Promise<void>) {
	const before = till.actions;
	await job();
	return till.actions - before;
}

test('everyday sales take few actions', async ({ till }) => {
	await till.open();
	const scanned = await count(till, async () => {
		await till.scan('8901003');
		await till.press('Take payment');
		await till.press('Exact');
		await till.press('Complete sale');
		await expect(till.cart()).toContainText('Sale complete');
	});
	const tapped = await count(till, async () => {
		await till.press(/Paracetamol/);
		await till.press('Take payment');
		await till.press('Exact');
		await till.press('Complete sale');
		await expect(till.cart()).toContainText('Sale complete');
	});
	const typed = await count(till, async () => {
		await till.type('para');
		await till.key('Enter');
		await till.key('F9');
		await till.press('Exact');
		await till.press('Complete sale');
		await expect(till.cart()).toContainText('Sale complete');
	});
	console.log(`actions for one sale: scanned ${scanned}, tapped ${tapped}, typed ${typed}`);
	expect(scanned).toBeLessThanOrEqual(4);
	expect(tapped).toBeLessThanOrEqual(4);
	expect(typed).toBeLessThanOrEqual(8);
});

test('the next customer needs no extra click', async ({ till }) => {
	await till.open();
	await till.scan('8901003');
	await till.press('Take payment');
	await till.press('Exact');
	await till.press('Complete sale');
	await expect(till.cart()).toContainText('Sale complete');
	await till.scan('8901012');
	await expect(till.cart()).toContainText('Salbutamol');
	await expect(till.cart()).not.toContainText('Artemether');
});

for (const gap of [0, 5, 10, 20, 30])
	test(`a scanner with ${gap} ms between keys is noticed`, async ({ till, page }) => {
		await till.open();
		await expect(till.total()).toBeVisible();
		await till.press(/Paracetamol/);
		const qty = page.getByLabel(/Quantity of/);
		await qty.focus();
		await page.evaluate(async (gap) => {
			let stamp = performance.now(); // as Windows stamps real keys, whatever the computer is doing
			for (const key of [...'8901003', 'Enter']) {
				const at = document.activeElement as HTMLInputElement;
				const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
				Object.defineProperty(event, 'timeStamp', { value: (stamp += gap) });
				const go = at.dispatchEvent(event);
				if (go && key.length === 1) {
					at.value += key;
					at.dispatchEvent(new InputEvent('input', { bubbles: true }));
				}
				const until = performance.now() + gap;
				while (performance.now() < until);
			}
		}, gap);
		await expect(till.cart()).toContainText('Artemether');
		await expect(page.getByLabel(/Quantity of .Paracetamol/)).toHaveValue('1');
	});

test('a very fast typist is not taken for a scanner', async ({ till, page }) => {
	await till.open();
	await till.press(/Paracetamol/);
	await page.getByLabel(/Quantity of/).focus();
	await page.evaluate(async () => {
		for (const key of [...'1250', 'Enter']) {
			const at = document.activeElement as HTMLInputElement;
			at.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
			if (key.length === 1) {
				at.value = key === '1' ? key : at.value + key;
				at.dispatchEvent(new InputEvent('input', { bubbles: true }));
			}
			const until = performance.now() + 60; // about 200 words a minute
			while (performance.now() < until);
		}
	});
	await expect(page.getByLabel(/Quantity of/)).toHaveValue('1250');
});

test('answers appear before a person notices a wait', async ({ till, page }) => {
	await till.open();
	await expect(till.button(/Paracetamol/)).toBeVisible();
	// The best of five: other programs may be busy, but the app itself must be quick.
	const ms = await page.evaluate(async () => {
		const one = async () => {
		const total = () => document.querySelector('[data-testid=total]')!.textContent!;
		const product = [...document.querySelectorAll('button')].find((b) => b.textContent!.includes('Paracetamol'))!;
		const before = total();
		const start = performance.now();
		product.click();
		while (total() === before) await new Promise(requestAnimationFrame);
		return performance.now() - start;
		};
		let best = Infinity;
		for (let i = 0; i < 5; i++) best = Math.min(best, await one());
		return best;
	});
	console.log(`tap to new total: ${Math.round(ms)} ms`);
	expect(ms).toBeLessThan(100);
});
