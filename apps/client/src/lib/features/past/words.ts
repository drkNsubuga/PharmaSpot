import type { Change } from '../../bindings/Change.ts';
import { fullDay, money } from '../../shop.svelte.ts';
import { ltr, t, type Key } from '../../text.svelte.ts';
import en from '../../texts/en.json';
import { reasonName, unitLow } from '../../units.ts';

export const method = (m: string) => t(m === 'cash' ? 'cash' : m === 'mobile' ? 'mobile_money' : 'card');

/** A stored English word in the language of the shop. An unknown one stays as it is. */
const word = (key: string, stored: string) => (key in en ? t(key as Key) : ltr(stored));
export const refundReason = (stored: string) => word(`refund_${stored}`, stored);
const stockReason = (stored: string) => {
	const name = reasonName(stored);
	return name && name === stored ? ltr(name) : name; // somebody typed it
};

/** What happened, in a sentence, and what somebody wrote about it. */
export function changeText(c: Change): { text: string; note: string } {
	const off = c.action === 'second_folder' && !c.about ? 'change_second_folder_off' : c.action === 'vat_rate' && c.about === '0.00%' ? 'change_vat_off' : '';
	const key = off || `change_${c.action}`;
	if (!(key in en)) return { text: t('change_unknown', { about: ltr(`${c.action.replaceAll('_', ' ')} ${c.about}`.trim()) }), note: '' };
	const gap = c.amount;
	const text = t(key as Key, {
		about: ltr(c.about || '–'),
		money: money(gap),
		count: ltr(gap),
		amount: `${ltr(gap)}${c.note ? ` × ${unitLow(c.note)}` : ''}`,
		reason: word(`${c.action === 'exported' ? 'sheet' : 'cash'}_${c.reason}`, c.reason || '–'),
		right: ltr(c.note),
		result: gap === 0 ? t('exactly_right') : gap < 0 ? t('short_by', { money: money(-gap) }) : t('over_by', { money: money(gap) }),
		when: fullDay(gap, true)
	});
	const note: Record<string, () => string> = {
		refund: () => refundReason(c.reason),
		count: () => stockReason(c.reason),
		disposal: () => stockReason(c.reason),
		cash_move: () => ltr(c.note),
		cash_undone: () => ltr(c.note),
		backup_failed: () => ltr(c.note),
		exported: () => ltr(c.note)
	};
	return { text, note: c.note || c.reason ? (note[c.action]?.() ?? '') : '' };
}
