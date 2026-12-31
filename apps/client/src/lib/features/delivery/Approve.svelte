<script lang="ts">
	import { untrack } from 'svelte';
	import { call } from '../../core.ts';
	import type { Delivery } from '../../bindings/Delivery.ts';
	import { ownerDid } from '../../owner.svelte.ts';
		import { amount, money, month, parseMoney } from '../../shop.svelte.ts';
	import { expiresIn, ltr, t } from '../../text.svelte.ts';
	import { unitLow } from '../../units.ts';
	import MoneyField from '../../ui/MoneyField.svelte';
	import Button from '../../ui/Button.svelte';
	import { fullName } from '../sell/sale.svelte.ts';

	type Props = { delivery: Delivery; approved: () => void; recount: () => void };
	let { delivery, approved, recount }: Props = $props();

	const first = untrack(() => delivery);
	let costs = $state(first.lines.map((l) => (l.last_cost ? amount(l.last_cost) : '')));
	let stated = $state('');
	const paid = $derived(costs.map((c) => parseMoney(c)));
	const sum = $derived(delivery.lines.reduce((s, l, i) => s + (paid[i] ?? 0) * l.line.qty, 0));
	const invoice = $derived(parseMoney(stated));
	const gap = $derived(invoice === null ? null : invoice - sum);
	/** What the shop keeps of the price: the VAT inside it goes to the tax authority. */
	const own = (i: number) => delivery.lines[i].sells_for - delivery.lines[i].vat;
	const up = (i: number) => (delivery.lines[i].last_cost && paid[i] ? Math.round((paid[i]! / delivery.lines[i].last_cost - 1) * 100) : 0);

	async function approve() {
		const input = { id: delivery.id, stated: invoice, costs: paid.map((p) => p ?? 0) };
		if (await ownerDid(t('why_approve'), () => call('delivery_approve', { input }))) approved();
	}
	async function again() {
		if (await ownerDid(t('why_approve'), () => call('delivery_recount', { id: delivery.id }))) recount();
	}
</script>

<div class="card overflow-x-auto">
	<table class="rows">
		<thead><tr><th scope="col" class="w-[32%]">{t('product')}</th><th scope="col">{t('counted')}</th><th scope="col">{t('batch')}</th><th scope="col">{t('cost_each')}</th><th scope="col">{t('sells_for')}</th></tr></thead>
		<tbody>
			{#each delivery.lines as l, i (i)}
				<tr>
					<th scope="row"><b>{fullName(l.product)}</b>
						{#if (l.months_left ?? 99) <= 6}<br /><span class="rounded-full bg-warn-bg px-2.5 text-[0.8125rem] font-bold text-warn">{expiresIn(l.months_left ?? 0)}</span>{/if}
						{#if up(i) >= 5}<br /><span class="rounded-full bg-warn-bg px-2.5 text-[0.8125rem] font-bold text-warn">{t('cost_up', { percent: up(i) })}</span>{/if}
					</th>
					<td data-label={t('counted')}>{ltr(`${l.line.qty} × ${unitLow(l.line.pack)}`)}</td>
					<td data-label={t('batch')}>{ltr(l.line.batch)}<br />{month(l.line.expires)}</td>
					<td data-label={t('cost_each')}><MoneyField label={t('cost_of', { name: fullName(l.product) })} bind:value={costs[i]} /></td>
					<td data-label={t('sells_for')}>{money(l.sells_for)}{#if paid[i]}<br /><span class="text-sm {paid[i]! >= own(i) ? 'font-bold text-bad' : 'text-muted'}">{t('margin', { percent: Math.round((1 - paid[i]! / own(i)) * 100) })}</span>{/if}</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>
<div class="card flex flex-col gap-3 p-4">
	<label class="flex items-center justify-between gap-3"><span>{t('invoice_total')}</span><MoneyField class="w-44" bind:value={stated} /></label>
	<div class="flex justify-between"><span>{t('counted_here')}</span><b class="tabular-nums">{money(sum)}</b></div>
	{#if gap !== null}<p role="status" class="note {gap ? 'bg-warn-bg text-warn' : 'bg-good-bg text-good'}">{gap === 0 ? t('totals_match') : gap > 0 ? t('less_than_invoice', { money: money(gap) }) : t('more_than_invoice', { money: money(-gap) })}</p>{/if}
</div>
<div class="mt-auto flex flex-col gap-2.5 md:flex-row md:justify-end"><Button onclick={again}>{t('send_back')}</Button><Button kind="main" disabled={paid.some((p) => p === null)} onclick={approve}>{t('approve_add')}</Button></div>
