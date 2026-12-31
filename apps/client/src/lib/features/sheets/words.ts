import type { ExportInput } from '../../bindings/ExportInput.ts';
import type { SheetWord } from '../../bindings/SheetWord.ts';
import { current, LANGUAGES, t, type Key } from '../../text.svelte.ts';

/** What a column can hold: the name in the core, and its heading. In the order of the template. */
export const COLUMNS: Record<string, Key> = {
	name: 'medicine_name', strength: 'strength', form: 'form', brand: 'sheet_brand', shelf: 'shelf', low: 'sheet_low', barcode: 'show_barcode',
	pack: 'sheet_pack', price: 'sheet_price', strip_size: 'sheet_strip_size', strip_price: 'sheet_strip_price', box_size: 'sheet_box_size', box_price: 'sheet_box_price',
	stock: 'sheet_qty', stock_pack: 'sheet_qty_pack', batch: 'batch', expires: 'sheet_expires', cost: 'sheet_cost', zero: 'zero_rule', vat: 'vat'
};
const PACKS = ['Tablet', 'Capsule', 'Bottle', 'Tube', 'Vial', 'Inhaler', 'Sachet', 'Piece', 'Strip', 'Box'];
const FORMS = ['tablet', 'capsule', 'syrup', 'cream', 'injection', 'inhaler', 'sachet', 'other'];
/** What can stand in a cell of an import. */
const VALUES: Record<string, Key> = {
	...Object.fromEntries(PACKS.map((p) => [p, `unit_${p.toLowerCase()}` as Key])),
	...Object.fromEntries(FORMS.map((f) => [f, `form_${f}` as Key])),
	warn: 'zero_warn', block: 'zero_block', vat_yes: 'vat_yes', vat_no: 'vat_no'
};
/** Another way to say the same. */
const ALSO: [string, Key][] = [['vat_yes', 'yes'], ['vat_no', 'no']];
/** Only in the files that PharmaSpot makes. */
const FILES: Record<string, Key> = {
	file_template: 'sheet_f_template', example: 'sheet_f_example', file_products: 'sheet_products', file_stock: 'sheet_stock', file_sales: 'sheet_sales',
	batch_cost: 'sheet_f_batch_cost', batch_cost_size: 'sheet_f_batch_cost_size', state: 'sheet_f_state', good: 'sheet_f_good', expired: 'alert_expired', recalled: 'recalled',
	day: 'sheet_f_day', time: 'sheet_f_time', receipt: 'receipt', what: 'sheet_f_what', sale: 'sheet_f_sale', refund: 'refund', product: 'product', sold_pack: 'sheet_f_pack',
	pack_size: 'sheet_f_pack_size', qty: 'sheet_f_quantity', pack_price: 'sheet_f_pack_price', paid: 'sheet_f_paid', vat_rate: 'sheet_f_vat_rate', line_vat: 'sheet_f_vat', line_cost: 'sheet_f_cost',
	method: 'sheet_f_method', cash: 'cash', mobile: 'mobile_money', card: 'card', reference: 'transaction_id', reason: 'sheet_f_reason',
	reason_wrong_item: 'refund_wrong_item', reason_changed_mind: 'refund_changed_mind', reason_damaged: 'refund_damaged', reason_recalled: 'refund_recalled'
};

/** Everything that can stand in our own files, in every language: a shop may have made its file before it changed the language. */
export const known = (): SheetWord[] =>
	Object.values(LANGUAGES).flatMap(({ texts }) => [...Object.entries({ ...COLUMNS, ...VALUES }), ...ALSO].flatMap(([key, name]) => (texts[name] ? [{ text: texts[name], key }] : [])));

/** An order for a file in the language of the screen. */
export const order = (what: string, period = 'month', from = '', to = ''): ExportInput => ({
	what, period, from, to,
	words: Object.fromEntries(Object.entries({ ...COLUMNS, ...VALUES, ...FILES }).map(([key, name]) => [key, t(name)])),
	mirrored: LANGUAGES[current()].dir === 'rtl'
});
