import { goto } from '$app/navigation';
import { printReceipt } from './print.svelte.ts';
import { sound } from '../../sound.ts';
import { call, isCoreError } from '../../core.ts';
import type { Held } from '../../bindings/Held.ts';
import type { Cart } from '../../bindings/Cart.ts';
import type { CartLine } from '../../bindings/CartLine.ts';
import type { Product } from '../../bindings/Product.ts';
import type { Quote } from '../../bindings/Quote.ts';
import type { Receipt } from '../../bindings/Receipt.ts';
import { asOwner, ownerDid } from '../../owner.svelte.ts';
import { attempt } from '../../problem.svelte.ts';
import { app, month } from '../../shop.svelte.ts';
import { errorText, ltr, t } from '../../text.svelte.ts';

interface Message {
	tone: 'info' | 'good' | 'warn' | 'bad';
	title: string;
	text: string;
	action?: string;
	run?: () => void;
}

export const fullName = (p: Product) => ltr(`${p.name} ${p.strength}`.trim());
const DRAFT = 'sale';
export const LOOKS_LIKE_BARCODE = /^\d{6,}$/;

/** The sale on the screen. The core works out every price and rule. */
class CurrentSale {
	lines = $state<CartLine[]>([]);
	percent = $state(0);
	amount = $state(0);
	quote = $state<Quote | null>(null);
	mode = $state<'cart' | 'pay' | 'done'>('cart');
	receipt = $state<Receipt | null>(null);
	/** While payment opens, digits are kept here, so a fast cashier loses none. Null when it is not opening. */
	early: string | null = null;
	message = $state<Message | null>(null);
	/** Sales on hold, while the cashier chooses one. */
	choosing = $state<Held[] | null>(null);
	query = $state('');
	results = $state<Product[]>([]);
	popular = $state<Product[]>([]);
	selected = $state(-1);
	/** Set by the page: puts the cursor back in the search box. */
	focus = () => {};

	/** Stays the same until the cart changes, so paying again after a power cut never charges twice. */
	#id = '';
	#opened = false;
	/** What the last scan, tap or typed quantity started. */
	#work: Promise<unknown> = Promise.resolve();
	#scans: Promise<unknown> = Promise.resolve();
	#asked = 0;
	#searched = 0;

	get cart(): Cart {
		return { lines: $state.snapshot(this.lines), percent: this.percent, amount: this.amount };
	}

	/** Shows the sale. It survives visits to other pages, and the power going off. */
	async open() {
		this.search();
		this.focus();
		this.loadPopular();
		if (this.#opened) return this.price();
		this.#opened = true;
		const saved = JSON.parse(localStorage.getItem(DRAFT) ?? 'null') as { id: string; cart: Cart } | null;
		if (!saved?.cart.lines.length) return;
		await this.#show(saved.cart);
		if (!this.quote) return this.clear(); // a product that is gone
		this.#id = saved.id;
		this.#save();
		this.message = { tone: 'info', title: t('sale_back'), text: t('sale_back_help') };
	}

	#save() {
		localStorage.setItem(DRAFT, JSON.stringify({ id: this.#id, cart: this.cart }));
	}

	async loadPopular() {
		this.popular = await call('popular', {});
	}

	/** False when a newer search has replaced this one. */
	async search(): Promise<boolean> {
		const turn = ++this.#searched;
		this.selected = -1;
		const found = await attempt(() => call('search', { query: this.query, limit: 60 }));
		if (!found || turn !== this.#searched) return false;
		this.results = found;
		this.selected = -1;
		return true;
	}

	/** Enter adds a product only when exactly one matches, or when the cashier picked it. */
	submit() {
		return (this.#work = this.#submit());
	}

	async #submit() {
		if (this.selected >= 0) return this.#add(this.results[this.selected]);
		const q = this.query.trim();
		if (!q) return;
		if (LOOKS_LIKE_BARCODE.test(q)) return this.#scan(q);
		// Enter pressed twice adds once: the second press replaces the first.
		if (!(await this.search())) return;
		if (this.results.length === 1) await this.#add(this.results[0]);
		else if (this.results.length > 1) this.message = { tone: 'info', title: t('many_match', { count: this.results.length }), text: t('many_match_help') };
	}

	/** One scan after another, so the answer to a later one is never covered by an earlier one. */
	scan(code: string) {
		return (this.#work = this.#scans = this.#scans.catch(() => {}).then(() => this.#scan(code)));
	}

	async #scan(code: string) {
		this.query = '';
		// The barcode on a receipt: the customer brings something back.
		if (/^T\d+-\d{6,}$/i.test(code)) return goto(`/refund?find=${encodeURIComponent(code)}`);
		try {
			const hit = await call('scan', { code });
			await this.#add(hit.product, hit.unit);
		} catch (e) {
			if (!isCoreError(e)) throw e;
			sound('look');
			const unknown = e.code === 'unknown_barcode';
			this.message = { tone: 'bad', title: errorText(e), text: t('sale_safe'), ...(unknown && { action: t('add_this_product'), run: () => goto(`/stock/product?sale=1&code=${encodeURIComponent(code)}`) }) };
		}
		this.search();
		this.focus();
	}

	add(p: Product, unit?: number) {
		return (this.#work = this.#add(p, unit));
	}

	async #add(p: Product, unit = Math.min(1, p.units.length - 1)) {
		this.selected = -1;
		if (this.query) {
			this.query = '';
			this.search();
		}
		this.focus();
		const name = fullName(p);
		if (p.recalled_stock && p.stock <= 0) {
			sound('look');
			this.message = { tone: 'bad', title: t('cannot_sell', { name }), text: t('recalled_help', { batch: ltr(p.recalled_batches) }), action: t('details'), run: () => goto(`/more/recall?product=${p.id}&batch=${encodeURIComponent(p.recalled_batches.split(', ')[0])}`) };
			return;
		}
		if (p.alert === 'expired') {
			sound('look');
			this.message = { tone: 'bad', title: t('cannot_sell', { name }), text: t('expired_help', { shelf: ltr(p.shelf || '–') }) };
			return;
		}
		if (p.units[unit].price <= 0) {
			sound('look');
			this.message = { tone: 'bad', title: t('error_no_price', { about: name }), text: t('no_price_help'), action: t('edit'), run: () => goto(`/stock/product?id=${p.id}`) };
			return;
		}
		this.choosing = null;
		if (this.mode === 'done') this.clear();
		const before = $state.snapshot(this.lines);
		const same = this.lines.find((l) => l.product_id === p.id && l.unit === unit);
		if (same) same.qty += 1;
		else this.lines.unshift({ key: 1 + Math.max(0, ...this.lines.map((l) => l.key)), product_id: p.id, unit, qty: 1, size: p.units[unit].size });
		this.mode = 'cart';
		sound(p.stock <= 0 ? 'look' : 'added');
		await this.price();
		const undo = { action: t('undo'), run: () => this.restore(before) };
		this.message =
			p.stock <= 0
				? { tone: 'warn', title: t('added', { name }), text: t('zero_help'), ...undo }
				: p.recalled_stock
					? { tone: 'warn', title: t('added', { name }), text: t('recalled_other', { good: ltr(p.batch), bad: ltr(p.recalled_batches) }), ...undo }
					: { tone: 'good', title: t('added', { name }), text: p.batch ? t('take_batch', { batch: ltr(p.batch), expires: month(p.expires), shelf: ltr(p.shelf || '–') }) : '', ...undo };
	}

	async restore(lines: CartLine[]) {
		this.lines = lines;
		this.message = null;
		await this.price();
		this.focus();
	}

	/** Lines are found by their key, never by position: a fast second click must not hit another line. */
	#line(key: number) {
		return this.lines.find((l) => l.key === key);
	}

	setQty(key: number, qty: number) {
		const line = this.#line(key);
		if (line) line.qty = qty;
		return this.price();
	}

	setUnit(key: number, unit: number) {
		const line = this.#line(key);
		if (!line || line.unit === unit) return;
		const same = this.lines.find((l) => l.product_id === line.product_id && l.unit === unit);
		if (same) line.qty += same.qty;
		line.unit = unit;
		line.size = this.quote?.lines.find((l) => l.key === key)?.product.units[unit]?.size ?? 0;
		if (same) this.lines = this.lines.filter((l) => l.key !== same.key);
		return this.price();
	}

	remove(key: number, name: string) {
		const before = $state.snapshot(this.lines);
		this.lines = this.lines.filter((l) => l.key !== key);
		if (this.lines.length === before.length) return;
		this.message = { tone: 'info', title: t('removed', { name }), text: '', action: t('undo'), run: () => this.restore(before) };
		return this.price();
	}

	price() {
		return (this.#work = this.#price());
	}

	async #price() {
		const turn = ++this.#asked;
		this.#id = '';
		this.#save();
		const quote = this.lines.length ? await attempt(() => call('sale_quote', { cart: this.cart })) : null;
		if (turn !== this.#asked) return;
		this.quote = quote;
		// Somebody changed the packs of a product in the meantime: the core found the right one again.
		for (const q of quote?.lines ?? []) {
			const line = this.#line(q.key);
			const size = q.product.units[q.unit].size;
			if (line && (line.unit !== q.unit || (line.size && line.size !== size))) [line.unit, line.qty, line.size] = [q.unit, q.qty, size];
		}
	}

	async discount(percent: number, amount: number): Promise<boolean> {
		const cart = { ...this.cart, percent, amount };
		const quote = await attempt(() => call('sale_quote', { cart }));
		if (!quote) return false;
		if (quote.owner_needed && !(await ownerDid(t('why_discount', { limit: app.shop?.discount_limit ?? 0 })))) return false;
		[this.percent, this.amount] = [percent, amount];
		await this.price();
		return true;
	}

	/** Waits for the last item, so a quick F9 is never lost and never pays an old total. */
	async startPay() {
		if (this.mode === 'pay' || this.early !== null) return;
		this.early = '';
		await this.#scans;
		for (let work; work !== this.#work; ) await (work = this.#work);
		if (!this.quote || this.mode !== 'cart') {
			this.early = null;
			return;
		}
		this.#id ||= crypto.randomUUID();
		this.#save();
		this.mode = 'pay';
	}

	async finish(method: string, given: number, reference: string) {
		const pay = () => call('sale_complete', { id: this.#id, cart: this.cart, pay: { method, given, reference } });
		const receipt = await attempt(() => asOwner(t('why_discount', { limit: app.shop?.discount_limit ?? 0 }), pay));
		if (!receipt) return;
		this.clear();
		this.receipt = receipt;
		this.mode = 'done';
		if (app.shop?.receipt.automatic) printReceipt(receipt);
		call('owner_lock', {});
		this.search();
		this.focus();
	}

	clear() {
		this.lines = [];
		this.percent = this.amount = 0;
		this.quote = this.receipt = this.message = null;
		this.mode = 'cart';
		this.#id = '';
		this.#asked++; // an answer still on its way belongs to the old cart
		this.#save();
	}

	/** The till is free at once, so the next customer does not wait for the disk. */
	async hold() {
		const cart = this.cart;
		this.clear();
		this.message = { tone: 'info', title: t('held_title'), text: t('held_help') };
		this.focus();
		try {
			await call('hold', { cart });
			await app.refresh();
		} catch (e) {
			if (!isCoreError(e)) throw e;
			this.#show(cart);
			this.message = { tone: 'bad', title: errorText(e), text: t('hold_failed') };
		}
	}

	/** One sale on hold comes back at once. With more, the cashier chooses. */
	async resume() {
		const held = (await attempt(() => call('held', {}))) ?? [];
		if (held.length === 1) return this.bringBack(held[0].id);
		if (this.mode === 'done') this.clear();
		this.choosing = held.length ? held : null;
	}

	async bringBack(id: string) {
		const cart = await attempt(() => call('resume', { id }));
		this.choosing = null;
		if (!cart) return;
		this.focus();
		await Promise.all([this.#show(cart), app.refresh()]);
	}

	/** The customer did not come back. */
	async dropHeld(id: string) {
		await attempt(() => call('held_drop', { id }));
		this.choosing = this.choosing?.filter((h) => h.id !== id) ?? null;
		if (!this.choosing?.length) this.choosing = null;
		await app.refresh();
	}

	/** Takes everything off at once, and can be undone. */
	empty() {
		const before = this.cart;
		this.clear();
		this.message = { tone: 'info', title: t('sale_emptied'), text: '', action: t('undo'), run: () => this.#show(before) };
		this.focus();
	}

	#show(cart: Cart) {
		this.clear();
		[this.lines, this.percent, this.amount] = [cart.lines, cart.percent, cart.amount];
		return this.price();
	}
}

export const sale = new CurrentSale();
export type Sale = CurrentSale;
