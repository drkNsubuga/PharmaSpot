import type { Approval } from './bindings/Approval.ts';
import type { Backups } from './bindings/Backups.ts';
import type { Cart } from './bindings/Cart.ts';
import type { CashCheck } from './bindings/CashCheck.ts';
import type { CashInput } from './bindings/CashInput.ts';
import type { CashMove } from './bindings/CashMove.ts';
import type { CashWaiting } from './bindings/CashWaiting.ts';
import type { CashUp } from './bindings/CashUp.ts';
import type { Change } from './bindings/Change.ts';
import type { Counted } from './bindings/Counted.ts';
import type { Delivery } from './bindings/Delivery.ts';
import type { DeliveryInput } from './bindings/DeliveryInput.ts';
import type { Difference } from './bindings/Difference.ts';
import type { Error as CoreError } from './bindings/Error.ts';
import type { Held } from './bindings/Held.ts';
import type { PastDelivery } from './bindings/PastDelivery.ts';
import type { PastMark } from './bindings/PastMark.ts';
import type { PastPage } from './bindings/PastPage.ts';
import type { PastReceipt } from './bindings/PastReceipt.ts';
import type { PastSale } from './bindings/PastSale.ts';
import type { PastTotals } from './bindings/PastTotals.ts';
import type { Pay } from './bindings/Pay.ts';
import type { Product } from './bindings/Product.ts';
import type { ProductInput } from './bindings/ProductInput.ts';
import type { Quote } from './bindings/Quote.ts';
import type { Recall } from './bindings/Recall.ts';
import type { RecallMatch } from './bindings/RecallMatch.ts';
import type { Receipt } from './bindings/Receipt.ts';
import type { RefundDone } from './bindings/RefundDone.ts';
import type { RefundInput } from './bindings/RefundInput.ts';
import type { Scanned } from './bindings/Scanned.ts';
import type { ExportInput } from './bindings/ExportInput.ts';
import type { SheetCheck } from './bindings/SheetCheck.ts';
import type { SheetFile } from './bindings/SheetFile.ts';
import type { SheetRead } from './bindings/SheetRead.ts';
import type { SheetWord } from './bindings/SheetWord.ts';
import type { Setup } from './bindings/Setup.ts';
import type { Shop } from './bindings/Shop.ts';
import type { Status } from './bindings/Status.ts';
import type { StockDetail } from './bindings/StockDetail.ts';
import type { StrengthIdea } from './bindings/StrengthIdea.ts';
import type { StrengthInput } from './bindings/StrengthInput.ts';
import type { Today } from './bindings/Today.ts';
import type { V1Picture } from './bindings/V1Picture.ts';
import type { V1Summary } from './bindings/V1Summary.ts';

/** Every command of the core: [arguments, answer]. Keep in step with crates/core/src/api.rs. */
interface Api {
	status: [object, Status];
	/** The date of the computer was checked and is right. An earlier date than before needs the owner. */
	clock_right: [object, null];
	setup: [{ input: Setup }, string];
	save_shop: [{ shop: Shop }, Shop];
	/** The logo for an <img>, or "". */
	logo: [object, string];
	save_logo: [{ content: string }, string];
	owner_unlock: [{ pin: string }, null];
	owner_lock: [object, null];
	/** Does nothing except ask for the PIN when it is needed. */
	owner_confirm: [object, null];
	owner_recover: [{ code: string; pin: string }, string];
	owner_change_pin: [{ pin: string }, null];
	/** A new recovery code. The old one stops working. */
	owner_new_code: [object, string];
	search: [{ query: string; limit: number }, Product[]];
	/** Sold most in the last 30 days. */
	popular: [object, Product[]];
	scan: [{ code: string }, Scanned];
	product: [{ id: string }, Product];
	/** Data addresses for <img>, by product. */
	pictures: [{ ids: string[] }, Record<string, string>];
	save_product: [{ input: ProductInput }, Product];
	/** Takes a product off Sell and Stock, or brings it back. */
	product_retire: [{ id: string; retired: boolean }, null];
	retired: [object, Product[]];
	/** The owner looked at prices that staff typed. No ids: all of them. */
	products_checked: [{ ids: string[] }, null];
	/** With VAT or exempt, for many at once. Answers how many changed. */
	products_vat: [{ ids: string[]; vat: boolean }, number];
	/** Puts many on one shelf. Answers how many changed. */
	products_shelf: [{ ids: string[]; shelf: string }, number];
	/** Products without a strength, and how their names could be split. Nothing is saved. */
	strengths: [object, StrengthIdea[]];
	/** Saves what the owner confirmed: all or nothing. */
	products_strength: [{ list: StrengthInput[] }, number];
	sale_quote: [{ cart: Cart }, Quote];
	sale_complete: [{ id: string; cart: Cart; pay: Pay }, Receipt];
	hold: [{ cart: Cart }, null];
	held: [object, Held[]];
	resume: [{ id: string }, Cart];
	held_drop: [{ id: string }, null];
	receipts: [{ query: string }, Receipt[]];
	refund: [{ input: RefundInput }, RefundDone];
	/** Batches that begin with a number, or everything recalled now. */
	recall_find: [{ code: string }, RecallMatch[]];
	/** Stops a batch at once. Needs no PIN; allowing it again does. */
	recall_start: [{ product: string; code: string }, null];
	recall_lift: [{ product: string; code: string }, null];
	recall: [{ product: string; code: string }, Recall];
	stock_list: [{ query: string }, Product[]];
	stock_detail: [{ id: string }, StockDetail];
	/** Throws stock of one batch away: "expired", "damaged" or "recalled". */
	dispose: [{ batch: string; qty: number; reason: string }, null];
	batch_correct: [{ batch: string; code: string; expires: string }, null];
	/** Kept with a count, so what is sold afterwards is not taken for a mistake. */
	stock_mark: [object, number];
	count_compare: [{ lines: Counted[] }, Difference[]];
	count_apply: [{ lines: Counted[]; reason: string }, Difference[]];
	delivery_count: [{ input: DeliveryInput }, string];
	deliveries: [object, Delivery[]];
	delivery_recount: [{ id: string }, null];
	delivery_approve: [{ input: Approval }, null];
	/** Money into or out of the drawer without a sale. Anyone may write it down. */
	cash_move: [{ input: CashInput }, null];
	/** Since the last cash-up, newest first. */
	cash_moves: [object, CashMove[]];
	cash_undo: [{ id: string }, null];
	/** Counted while the owner is away. It never says whether the count is right. */
	cash_send: [{ id: string; counted: number; note: string }, null];
	cash_waiting: [object, CashWaiting[]];
	cash_approve: [{ id: string; note: string }, null];
	cash_check: [object, CashCheck];
	day_close: [{ counted: number; leave: number; note: string }, number];
	report_today: [object, Today];
	/** "today", "yesterday", "week", "month", or "dates" with the first and the last day, such as "2026-12-28". */
	past_totals: [{ period: string; from: string; to: string }, PastTotals];
	/** Long lists come in pages, newest first. `after` is `next` of the page before. */
	past_sales: [{ from: string; to: string; after: PastMark | null }, PastPage<PastSale>];
	past_sale: [{ id: string }, PastReceipt];
	past_cash_ups: [{ after: PastMark | null }, PastPage<CashUp>];
	past_deliveries: [{ after: PastMark | null }, PastPage<PastDelivery>];
	/** "", "money", "stock", "products" or "shop". */
	past_changes: [{ kind: string; after: PastMark | null }, PastPage<Change>];
	backups: [object, Backups];
	backup_now: [object, string];
	/** Another folder that gets every copy. "": no longer. */
	backup_second: [{ folder: string }, null];
	restore: [{ name: string }, null];
	/** A spreadsheet in base64. Says what each column holds, and changes nothing. */
	sheet_read: [{ file: string; words: SheetWord[] }, SheetRead];
	/** What each column holds, or "". Shows what would come in. */
	sheet_check: [{ columns: string[] }, SheetCheck];
	/** Saves what `sheet_check` showed: all of it, or nothing. */
	sheet_import: [object, SheetCheck];
	/** Use `saveSheet`. */
	sheet_export: [{ input: ExportInput }, SheetFile];
	/** PharmaSpot 1.x: a backup in base64, or null to look for it on this computer. */
	v1_read: [{ file: string | null }, V1Summary | null];
	v1_import: [object, V1Summary];
	v1_next_picture: [object, V1Picture | null];
	v1_save_picture: [{ content: string }, null];
}

export type { CoreError };
export const isCoreError = (e: unknown): e is CoreError =>
	typeof e === 'object' && e !== null && 'code' in e && 'about' in e;

export const isDesktop = () => '__TAURI_INTERNALS__' in window;

/** Opens a page about PharmaSpot in the browser. The desktop app refuses any other address. */
export async function openPage(address: string): Promise<void> {
	const { invoke } = await import('@tauri-apps/api/core');
	await invoke('open_page', { address });
}

/** The system asks for a folder. Only the installed app can do this. */
export async function pickFolder(): Promise<string | null> {
	const { invoke } = await import('@tauri-apps/api/core');
	return invoke('pick_folder');
}

/**
 * Makes a spreadsheet and saves it where the person wants. False when they went back.
 * In the app the file goes from the core to the disk, so the screens never write files.
 */
export async function saveSheet(input: ExportInput): Promise<boolean> {
	if (isDesktop()) {
		const { invoke } = await import('@tauri-apps/api/core');
		return invoke('save_sheet', { input });
	}
	const { name, content } = await call('sheet_export', { input });
	const bytes = Uint8Array.from(atob(content), (c) => c.charCodeAt(0));
	const address = URL.createObjectURL(new Blob([bytes]));
	Object.assign(document.createElement('a'), { href: address, download: name }).click();
	setTimeout(() => URL.revokeObjectURL(address), 60_000);
	return true;
}

/** In the app this reaches Rust through Tauri. The web build talks to crates/devserver. */
async function send(name: string, args: object): Promise<unknown> {
	if (isDesktop()) {
		const { invoke } = await import('@tauri-apps/api/core');
		return invoke('core', { name, args });
	}
	const shop = new URLSearchParams(location.search).get('shop') ?? sessionStorage.getItem('shop') ?? 'demo';
	sessionStorage.setItem('shop', shop);
	const reply = await fetch('/call', { method: 'POST', headers: { 'x-shop': shop }, body: JSON.stringify({ name, args }) });
	const body = await reply.json();
	if (!reply.ok) throw body;
	return body;
}

let last: Promise<unknown> = Promise.resolve();

/** Commands run one after another, in the order the screen asked. So "lock" can never be overtaken by "show profit". */
export function call<K extends keyof Api>(name: K, args: Api[K][0]): Promise<Api[K][1]> {
	const mine = last.then(() => send(name, args));
	last = mine.catch((e) => {
		if (isCoreError(e) && e.code === 'clock_ahead') window.dispatchEvent(new Event('clock_ahead')); // +layout.svelte asks about it
	});
	return mine as Promise<Api[K][1]>;
}
