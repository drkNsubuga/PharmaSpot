import { tick } from 'svelte';
import type { Receipt } from '../../bindings/Receipt.ts';

/** The receipt on the paper. PrintedReceipt.svelte draws it; the screen never shows it. */
export const paper = $state<{ receipt: Receipt | null }>({ receipt: null });

export async function printReceipt(receipt: Receipt) {
	paper.receipt = receipt;
	await tick();
	window.print();
}
