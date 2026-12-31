import { call } from './core.ts';
import type { Shop } from './bindings/Shop.ts';
import { ltr, setLanguage } from './text.svelte.ts';

class State {
	shop = $state<Shop | null>(null);
	waiting = $state(0);
	held = $state(0);
	ready = $state(false);

	async refresh() {
		const s = await call('status', {});
		this.shop = s.shop;
		this.waiting = s.deliveries_waiting;
		this.held = s.held_sales;
		this.ready = true;
		setLanguage(new URLSearchParams(location.search).get('lang') ?? s.shop?.language ?? 'en');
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
export const clockTime = (at: number) => ltr(new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', timeZone: zone() }));
export const shortDay = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', timeZone: zone() }));
export const fullDate = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { day: '2-digit', month: '2-digit', year: 'numeric', timeZone: zone() }));
export const longDay = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', timeZone: zone() }));
/** "2028-06" → "06/2028" */
export const month = (expires: string) => ltr(expires ? expires.split('-').reverse().join('/') : '–');
