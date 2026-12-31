import { tick } from 'svelte';
import type { Receipt } from '../../bindings/Receipt.ts';
import type { Shop } from '../../bindings/Shop.ts';
import { call } from '../../core.ts';

/** What goes on paper. PrintedReceipt.svelte draws it; the screen never shows it. */
export const paper = $state<{ receipt: Receipt | null; shop: Shop | null; logo: string; copy: boolean }>({ receipt: null, shop: null, logo: '', copy: false });

/** `trying` prints with settings that are not saved yet. `copy` says on the paper that it is one, so nobody takes it for the first one. */
export async function printReceipt(receipt: Receipt, trying?: { shop: Shop; logo: string }, copy = false) {
	paper.logo = trying ? trying.logo : await call('logo', {}).catch(() => '');
	[paper.receipt, paper.shop, paper.copy] = [receipt, trying?.shop ?? null, copy];
	await tick();
	await Promise.all([...document.querySelectorAll<HTMLImageElement>('.paper img')].map((i) => i.decode().catch(() => {})));
	window.print();
}
