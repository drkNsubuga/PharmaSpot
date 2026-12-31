<script lang="ts">
	import type { PastReceipt } from '../../bindings/PastReceipt.ts';
	import { clockTime, dayMonth, fullDay, money } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { methodName, unitLow } from '../../units.ts';
	import Button from '../../ui/Button.svelte';
	import { printReceipt } from '../sell/print.svelte.ts';
	import { refundReason } from './words.ts';
	/** One old sale. It is only for reading and printing. */
	let { sale }: { sale: PastReceipt } = $props();
	const r = $derived(sale.receipt);
</script>

<div><h2 class="text-[1.375rem]">{t('receipt')} {ltr(r.number)}</h2><span class="text-muted">{fullDay(r.at)}, {clockTime(r.at)}</span></div>
<ul>
	{#each r.lines as l (l.id)}
		<li class="flex gap-3 border-b border-line py-2.5"><span class="min-w-0 flex-1"><b>{ltr(l.name)}</b><br /><span class="text-muted">{ltr(l.qty)} × {unitLow(l.unit)}</span>{#if l.batches}<br /><span class="text-muted">{t('batch')} {ltr(l.batches)}</span>{/if}</span><b class="shrink-0 tabular-nums">{money(l.qty * l.price)}</b></li>
	{/each}
</ul>
<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted">
	{#if r.discount}<dt>{t('discount')}</dt><dd>{money(-r.discount)}</dd>{/if}
	<dt>{t('total')}</dt><dd class="text-xl">{money(r.total)}</dd>
	{#if r.vat}<dt>{t('vat')}</dt><dd>{money(r.vat)}</dd>{/if}
	{#if r.refunded_vat}<dt>{t('vat_refunded')}</dt><dd>{money(-r.refunded_vat)}</dd>{/if}
	{#each r.paid as p (p.method)}
		<dt>{methodName(p.method)}</dt><dd>{money(p.given)}</dd>
		{#if p.reference}<dt>{t('transaction_id')}</dt><dd class="[overflow-wrap:anywhere]">{ltr(p.reference)}</dd>{/if}
	{/each}
	{#if r.change}<dt>{t('change')}</dt><dd>{money(r.change)}</dd>{/if}
</dl>
{#if sale.refunds.length}
	<section class="flex flex-col gap-2" aria-labelledby="refunds"><h3 id="refunds" class="font-bold">{t('refunds')}</h3>
		{#each sale.refunds as back, i (i)}
			<div class="note flex flex-col gap-1 bg-warn-bg">
				<div class="flex justify-between gap-3 font-bold text-warn"><span>{dayMonth(back.at)}, {clockTime(back.at)}</span><span class="shrink-0 tabular-nums">{money(-back.total)}</span></div>
				{#each back.lines as l, n (n)}<span>{ltr(l.name)}, {ltr(l.qty)} × {unitLow(l.unit)}</span>{/each}
				<span>{refundReason(back.reason)} · {t(back.to_shelf ? 'back_on_shelf' : 'set_aside')} · {back.ways.map((w) => (back.ways.length > 1 ? `${methodName(w.method)} ${money(w.amount)}` : methodName(w.method))).join(' + ')}</span>
			</div>
		{/each}
	</section>
{/if}
<div class="mt-auto flex flex-col pt-3"><Button onclick={() => printReceipt(r, undefined, true)}>{t('past_copy')}</Button></div>
