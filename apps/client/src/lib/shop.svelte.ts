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

const zone = () => app.shop?.time_zone;
export const clockTime = (at: number) => ltr(new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', timeZone: zone() }));
export const shortDay = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', timeZone: zone() }));
export const fullDate = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { day: '2-digit', month: '2-digit', year: 'numeric', timeZone: zone() }));
export const longDay = (at: number) => ltr(new Date(at).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', timeZone: zone() }));
/** "2028-06" → "06/2028" */
export const month = (expires: string) => ltr(expires ? expires.split('-').reverse().join('/') : '–');
