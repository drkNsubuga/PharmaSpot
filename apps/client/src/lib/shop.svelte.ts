import { call } from './core.ts';
import type { ClockDoubt } from './bindings/ClockDoubt.ts';
import type { Shop } from './bindings/Shop.ts';
import { CURRENCIES, CURRENCY_OF, NOTES } from './currency.ts';
import { version } from './version.svelte.ts';
import { LANGUAGES, locale, ltr, setLanguage } from './text.svelte.ts';

/** All countries by name, in the chosen language. The first four are the most likely. */
export function countries(): [string, string][] {
	const name = new Intl.DisplayNames([locale()], { type: 'region' });
	const first = ['UG', 'KE', 'TZ', 'RW'];
	const all = Object.keys(CURRENCY_OF).map((c) => [c, name.of(c) ?? c] as [string, string]);
	return [...first.map((c) => all.find(([code]) => code === c)!), ...all.filter(([c]) => !first.includes(c)).sort((x, y) => x[1].localeCompare(y[1]))];
}
/** "UGX, Ugandan Shilling" */
export function currencies(): [string, string][] {
	const name = new Intl.DisplayNames([locale()], { type: 'currency' });
	return [...CURRENCIES].sort().map((c) => [c, `${c}, ${name.of(c) ?? c}`]);
}

/** What this computer chose, otherwise what the shop uses, otherwise what the computer itself speaks. */
export function chooseLanguage(shop?: string) {
	const wanted = [new URLSearchParams(location.search).get('lang'), localStorage.getItem('language'), shop, ...navigator.languages.map((l) => l.split('-')[0])];
	setLanguage(wanted.find((l) => l && l in LANGUAGES) ?? 'en');
}

class State {
	shop = $state<Shop | null>(null);
	waiting = $state(0);
	held = $state(0);
	/** Drawers that were counted while the owner was away. */
	cashWaiting = $state(0);
	ready = $state(false);
	/** Set while the computer's clock looks wrong. */
	clock = $state<ClockDoubt | null>(null);

	async refresh() {
		const s = await call('status', {});
		this.shop = s.shop;
		this.waiting = s.deliveries_waiting;
		this.held = s.held_sales;
		this.cashWaiting = s.cash_waiting;
		this.clock = s.clock;
		version.mine = s.version;
		this.ready = true;
		chooseLanguage(s.shop?.language);
	}
	async checkClock() {
		this.clock = (await call('status', {})).clock;
	}
}
export const app = new State();

const scale = () => 10 ** (app.shop?.decimals ?? 0);

/** 1234 → "1,234" or "12.34", depending on the currency. */
export const amount = (minor: number) =>
	(minor / scale()).toLocaleString('en-US', { minimumFractionDigits: app.shop?.decimals ?? 0 });

/** The code and the number stay on one line: the space between them does not break. */
export const money = (minor: number) => ltr(`${minor < 0 ? '−' : ''}${app.shop?.currency ?? ''}\u00a0${amount(Math.abs(minor))}`);

/** "12.50" → 1250. Extra decimals are refused, never dropped: returns null for anything unclear. */
export function parseMoney(text: string): number | null {
	const clean = text.replace(/[,\s]/g, '');
	const match = /^(\d{1,12})(?:\.(\d*))?$/.exec(clean);
	const decimals = app.shop?.decimals ?? 0;
	if (!match || (match[2]?.length ?? 0) > decimals) return null;
	return Number(match[1]) * scale() + Number((match[2] ?? '').padEnd(decimals, '0') || 0);
}

/**
 * "25000" → "25,000", for a box somebody is typing in. Letters are left out.
 * Decimals stay, even where the currency has none: dropping the point would turn 1000.50 into 100,050.
 */
export function tidyMoney(text: string): string {
	const [whole, ...rest] = text.replace(/[^\d.]/g, '').split('.');
	const main = whole.replace(/^0+(?=\d)/, '').slice(0, 12).replace(/\B(?=(\d{3})+$)/g, ',');
	return rest.length ? `${main || '0'}.${rest.join('.')}` : main;
}

/** 1650 → "16.5%". Rates are hundredths of a percent. */
export const percent = (rate: number) => ltr(`${rate / 100}%`);
/** "16.5" or "16,5" → 1650. Null for anything else, also for 0 and above 50%, which the core refuses. */
export function parseRate(text: string): number | null {
	const match = /^(\d{1,2})(?:[.,](\d{1,2}))?$/.exec(text.trim());
	const rate = match ? Number(match[1]) * 100 + Number((match[2] ?? '').padEnd(2, '0')) : 0;
	return rate > 0 && rate <= 5000 ? rate : null;
}

/** Notes and coins of the currency, largest first. */
export const notes = () => (NOTES[app.shop?.currency ?? ''] ?? []).map((n) => n * scale());

/** The exact total, then what people really hand over: one or two notes. */
export function handedOver(total: number): number[] {
	const have = notes();
	if (!have.length) {
		const size = 10 ** (Math.max(1, String(total).length) - 1);
		return [...new Set([total, ...[1, 5, 10].map((n) => Math.ceil(total / (n * size)) * n * size)])].slice(0, 4);
	}
	const count = (amount: number) => have.reduce(([left, n], note) => [left % note, n + Math.floor(left / note)], [amount, 0])[1];
	const round = have.map((note) => Math.ceil(total / note) * note).filter((a) => a > total && count(a) <= 2);
	return [total, ...[...new Set(round)].sort((a, b) => a - b).slice(0, 3)];
}

const zone = () => app.shop?.time_zone;
/** Dates with words, or with am and pm, read in the direction of the language: no `ltr` around them. */
export const clockTime = (at: number) => new Date(at).toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit', timeZone: zone() });
/** "Wed 30", for a week in a chart. */
export const shortDay = (at: number) => new Date(at).toLocaleDateString(locale(), { weekday: 'short', day: 'numeric', timeZone: zone() });
/** "30 Dec", and "30 Dec 2026" when that is long ago. */
export const dayMonth = (at: number) => new Date(at).toLocaleDateString(locale(), { day: 'numeric', month: 'short', ...(Date.now() - at > 300 * 86_400_000 && { year: 'numeric' }), timeZone: zone() });
/** Arabic puts direction marks between the numbers, which would mix them up inside `ltr`. */
export const fullDate = (at: number) => ltr(new Date(at).toLocaleDateString(locale(), { day: '2-digit', month: '2-digit', year: 'numeric', timeZone: zone() }).replace(/\u200f/g, ''));
export const longDay = (at: number) => new Date(at).toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long', timeZone: zone() });
export const fullDay = (at: number, time = false) => new Date(at).toLocaleString(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', ...(time && { hour: '2-digit', minute: '2-digit' }), timeZone: zone() });
/** "2028-06" → "06/2028" */
export const month = (expires: string) => ltr(expires ? expires.split('-').reverse().join('/') : '–');
