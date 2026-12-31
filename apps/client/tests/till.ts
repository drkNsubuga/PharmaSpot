import { test as base, expect, type Locator, type Page } from '@playwright/test';

export { expect };
export const PIN = '2468';

/** A cashier at the till. Counts every key and click, so we can compare designs. */
export class Till {
	actions = 0;
	/** Errors a test causes on purpose. */
	expected: string[] = [];
	constructor(
		readonly page: Page,
		readonly shop: string
	) {}

	async open(path = '/', lang = 'en') {
		await this.page.goto(`${path}${path.includes('?') ? '&' : '?'}shop=${this.shop}&lang=${lang}`);
		await expect(this.page.locator('nav, main').first()).toBeVisible({ timeout: 15_000 }); // a busy computer starts slowly
	}
	async click(target: Locator) {
		this.actions++;
		await target.click();
	}
	button(name: string | RegExp) {
		return this.page.getByRole('button', { name, exact: typeof name === 'string' });
	}
	press(name: string | RegExp) {
		return this.click(this.button(name));
	}
	/** Types like a person: slower than a scanner. */
	async type(text: string) {
		this.actions += text.length;
		await this.page.keyboard.type(text, { delay: 60 });
	}
	async key(key: string) {
		this.actions++;
		await this.page.keyboard.press(key);
	}
	/** A USB scanner: a burst of keys and Enter, wherever the cursor is. */
	async scan(code: string) {
		this.actions++;
		await this.page.evaluate(async (code) => {
			// Windows stamps each key when it is pressed, so a busy computer does not stretch a scan.
			let at_ms = performance.now();
			const send = (key: string) => {
				const at = document.activeElement ?? document.body;
				const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
				Object.defineProperty(event, 'timeStamp', { value: (at_ms += 5) });
				const go = at.dispatchEvent(event);
				if (go && key.length === 1 && at instanceof HTMLInputElement) {
					at.value += key;
					at.dispatchEvent(new InputEvent('input', { bubbles: true }));
				} else if (go && key === 'Enter' && at instanceof HTMLButtonElement) at.click();
			};
			for (const c of code) send(c);
			send('Enter');
		}, code);
	}
	async pin(pin = PIN) {
		const box = this.page.getByLabel('Owner PIN, 4 digits');
		await expect(box).toBeVisible();
		await box.pressSequentially(pin);
	}
	/** At the first start: writes the recovery code down and types its end. */
	async codeOnPaper() {
		const code = (await this.page.getByTestId('recovery').innerText()).replace(/[^A-Z0-9-]/g, '');
		await this.press('I wrote it down');
		await this.page.getByLabel('Type the last 4 characters').fill(code.slice(-4).toLowerCase());
		await this.press('Continue');
		return code;
	}
	message() {
		return this.page.locator('main').getByRole('status').first();
	}
	total() {
		return this.page.getByTestId('total');
	}
	cart() {
		return this.page.getByRole('complementary');
	}
	/** Asks the core directly, to check what was really saved. */
	async core(name: string, args: object = {}) {
		const reply = await this.page.request.post('/call', { headers: { 'x-shop': this.shop }, data: { name, args } });
		return reply.json();
	}
	async stock(name: string): Promise<number> {
		return (await this.core('search', { query: name, limit: 1 }))[0].stock;
	}
}

export const test = base.extend<{ till: Till }>({
	till: async ({ page }, use, info) => {
		const errors: string[] = [];
		page.on('pageerror', (e) => errors.push(e.message));
		// Refusals of the core, and the speaker of this computer, are not mistakes of the page.
		const known = /422|audio device/;
		page.on('console', (m) => m.type() === 'error' && !known.test(m.text()) && errors.push(m.text()));
		const till = new Till(page, `demo-${info.testId}-${info.repeatEachIndex}-${info.retry}`);
		await use(till);
		expect(errors.filter((e) => !till.expected.some((x) => e.includes(x))), 'no errors in the page').toEqual([]);
	}
});
