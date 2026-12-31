import { call } from './core.ts';
import type { ClockDoubt } from './bindings/ClockDoubt.ts';
import type { Shop } from './bindings/Shop.ts';
import { version } from './version.svelte.ts';
import { LANGUAGES, locale, ltr, setLanguage } from './text.svelte.ts';

/**
 * Country → sign and decimals in daily use. Where the smallest coin is gone in practice, there are no decimals.
 * The first four are the most likely; the names come from the computer, in the chosen language.
 */
export const COUNTRIES: Record<string, [string, number]> = {
	UG: ['USh', 0], KE: ['KSh', 2], TZ: ['TSh', 0], RW: ['FRw', 0],
	AE: ['AED', 2], BD: ['৳', 2], BI: ['FBu', 0], BW: ['P', 2], CD: ['FC', 0], CI: ['CFA', 0], CM: ['FCFA', 0], DZ: ['DA', 2], EG: ['E£', 2], ET: ['Br', 2], GB: ['£', 2], GH: ['GH₵', 2],
	ID: ['Rp', 0], IN: ['₹', 2], IQ: ['IQD', 0], JO: ['JD', 3], KW: ['KD', 3], LK: ['Rs', 2], LR: ['L$', 2], LY: ['LD', 3], MA: ['DH', 2], MG: ['Ar', 0], MW: ['MK', 2], MY: ['RM', 2], MZ: ['MT', 2],
	NA: ['N$', 2], NG: ['₦', 2], NP: ['Rs', 2], PH: ['₱', 2], PK: ['Rs', 2], SA: ['SAR', 2], SD: ['SDG', 2], SL: ['Le', 2], SN: ['CFA', 0], SO: ['Sh.So.', 0], SS: ['SSP', 0], TN: ['DT', 3], US: ['$', 2],
	YE: ['YER', 0], ZA: ['R', 2], ZM: ['K', 2], ZW: ['$', 2]
};
export function countries(): [string, string][] {
	const name = new Intl.DisplayNames([locale()], { type: 'region' });
	const all = Object.keys(COUNTRIES).map((c) => [c, name.of(c) ?? c] as [string, string]);
	return [...all.slice(0, 4), ...all.slice(4).sort((a, b) => a[1].localeCompare(b[1]))];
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
	ready = $state(false);
	/** Set while the computer's clock looks wrong. */
	clock = $state<ClockDoubt | null>(null);

	async refresh() {
		const s = await call('status', {});
		this.shop = s.shop;
		this.waiting = s.deliveries_waiting;
		this.held = s.held_sales;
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

export const money = (minor: number) => ltr(`${minor < 0 ? '−' : ''}${app.shop?.currency ?? ''} ${amount(Math.abs(minor))}`);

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

/** Notes and coins in main units, largest first. */
const NOTES: Record<string, number[]> = {
	UG: [50000, 20000, 10000, 5000, 2000, 1000, 500, 200, 100],
	KE: [1000, 500, 200, 100, 50, 40, 20, 10, 5, 1],
	TZ: [10000, 5000, 2000, 1000, 500, 200, 100, 50],
	RW: [5000, 2000, 1000, 500, 100, 50, 20, 10]
};
export const notes = () => (NOTES[app.shop?.country ?? ''] ?? []).map((n) => n * scale());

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
export const shortDay = (at: number) => new Date(at).toLocaleDateString(locale(), { weekday: 'short', day: 'numeric', timeZone: zone() });
export const fullDate = (at: number) => ltr(new Date(at).toLocaleDateString(locale(), { day: '2-digit', month: '2-digit', year: 'numeric', timeZone: zone() }));
export const longDay = (at: number) => new Date(at).toLocaleDateString(locale(), { weekday: 'long', day: 'numeric', month: 'long', timeZone: zone() });
export const fullDay = (at: number, time = false) => new Date(at).toLocaleString(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', ...(time && { hour: '2-digit', minute: '2-digit' }), timeZone: zone() });
/** "2028-06" → "06/2028" */
export const month = (expires: string) => ltr(expires ? expires.split('-').reverse().join('/') : '–');
