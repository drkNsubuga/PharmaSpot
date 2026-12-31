import { ltr, t, type Key } from './text.svelte.ts';

/** Packs are stored by their English name, so a shop can change its language. Names that people typed stay as they are, also in Arabic. */
const KNOWN = ['tablet', 'capsule', 'bottle', 'tube', 'vial', 'inhaler', 'sachet', 'piece', 'strip', 'box'];
const FORMS = ['tablet', 'capsule', 'syrup', 'cream', 'injection', 'inhaler', 'sachet', 'other'];

/** "Strip", as on a button. */
export const unitName = (stored: string) => (KNOWN.includes(stored.toLowerCase()) ? t(`unit_${stored.toLowerCase()}` as Key) : ltr(stored));
/** "strip", inside a sentence. */
export const unitLow = (stored: string) => unitName(stored).toLocaleLowerCase();
/** What a scan sells when nobody chose a pack. The same rule as `usual` in catalog.rs. */
export const scanUnit = (units: { name: string }[]) => Number(!!units[1] && units[1].name !== 'Box');
/** "tablet", beside the name of a medicine. */
export const formName = (form: string) => (FORMS.includes(form) ? (form === 'other' ? '' : t(`form_${form}` as Key).toLocaleLowerCase()) : form);

/** How somebody paid: "cash", "mobile" or "card". */
export const methodName = (stored: string) => t(stored === 'cash' ? 'cash' : stored === 'mobile' ? 'mobile_money' : 'card');

/** Reasons are stored in English too. */
const REASONS: Record<string, Key> = {
	'Older counting mistakes': 'reason_older', Damaged: 'reason_damaged', Missing: 'reason_missing', 'Not sure': 'reason_unsure',
	expired: 'alert_expired', damaged: 'reason_damaged', recalled: 'recalled', 'Opening stock': 'opening_stock', 'Corrected batch': 'reason_batch'
};
export const reasonName = (stored: string) => (REASONS[stored] ? t(REASONS[stored]) : stored);
