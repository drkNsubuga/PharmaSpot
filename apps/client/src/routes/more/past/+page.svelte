<script lang="ts">
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { CashUp } from '#lib/bindings/CashUp.ts';
	import type { Change } from '#lib/bindings/Change.ts';
	import type { PastDelivery } from '#lib/bindings/PastDelivery.ts';
	import type { PastReceipt as Sale } from '#lib/bindings/PastReceipt.ts';
	import Compared from '#lib/features/cash/Compared.svelte';
	import { Pages } from '#lib/features/past/pages.svelte.ts';
	import PastList from '#lib/features/past/PastList.svelte';
	import PastReceipt from '#lib/features/past/PastReceipt.svelte';
	import PastSales from '#lib/features/past/PastSales.svelte';
	import { changeText } from '#lib/features/past/words.ts';
	import { lockOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { clockTime, fullDay, money, month } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import { unitLow } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Page from '#lib/ui/Page.svelte';

	type Part = 'sales' | 'cash' | 'deliveries' | 'changes';
	let part = $state<Part>('sales');
	let kind = $state('');
	const cashUps = new Pages<CashUp>((after) => call('past_cash_ups', { after }));
	const deliveries = new Pages<PastDelivery>((after) => call('past_deliveries', { after }));
	const changes = new Pages<Change>((after) => call('past_changes', { kind, after }));

	/** What is open beside the list. */
	let sale = $state<Sale | null>(null);
	let cash = $state<CashUp | null>(null);
	let delivery = $state<PastDelivery | null>(null);
	const isOpen = $derived(!!(sale || cash || delivery));
	const close = () => ([sale, cash, delivery] = [null, null, null]);
	function pick(next: Part) {
		close();
		if (next === 'cash') cashUps.start();
		if (next === 'deliveries') deliveries.start();
		if (next === 'changes') changes.start();
	}
	const openSale = async (id: string) => (sale = await attempt(() => call('past_sale', { id })));
	const leave = async () => {
		await lockOwner();
		goto('/');
	};
	const line = 'flex min-h-14 w-full flex-wrap items-center gap-x-4 px-4 py-2 text-start hover:bg-soft';
</script>

<Page title={t('past')} sideLabel={t('details')} side={isOpen ? details : undefined} sheet={isOpen}>
	{#snippet tools()}<Button onclick={leave}>{t('lock_now')}</Button>{/snippet}
	<Chips label={t('past_see')} options={[['sales', t('sales')], ['cash', t('past_cash_ups')], ['deliveries', t('nav_purchases')], ['changes', t('past_changes')]]} bind:value={part} {pick} />
	{#if part === 'sales'}<PastSales open={openSale} chosen={sale?.receipt.id} />
	{:else if part === 'cash'}
		<PastList pages={cashUps} label={t('past_cash_ups')} none={t('past_none')}>
			{#snippet row(c)}
				{const gap = $derived(c.counted - c.check.expected)}
				<button type="button" onclick={() => (cash = c)} aria-pressed={cash?.id === c.id} class="{line} {cash?.id === c.id ? 'bg-soft' : ''}">
					<span class="min-w-0 flex-1 basis-40"><b>{fullDay(c.at)}</b>, {clockTime(c.at)}{#if c.note}<br /><span class="text-sm text-muted">{ltr(c.note)}</span>{/if}</span>
					<span class="text-end"><b class="tabular-nums">{money(c.counted)}</b><br /><span class="text-sm {gap ? 'font-bold text-warn' : 'text-good'}">{gap === 0 ? t('exactly_right') : gap < 0 ? t('short_by', { money: money(-gap) }) : t('over_by', { money: money(gap) })}</span></span>
				</button>
			{/snippet}
		</PastList>
	{:else if part === 'deliveries'}
		<PastList pages={deliveries} label={t('nav_purchases')} none={t('past_none')}>
			{#snippet row(d)}
				<button type="button" onclick={() => (delivery = d)} aria-pressed={delivery?.id === d.id} class="{line} {delivery?.id === d.id ? 'bg-soft' : ''}">
					<span class="min-w-0 flex-1 basis-40"><b>{ltr(d.supplier)}</b><br /><span class="text-sm text-muted">{[fullDay(d.at), d.invoice && `${t('invoice_number')}: ${ltr(d.invoice)}`].filter(Boolean).join(' · ')}<br />{ltr(d.lines[0]?.name ?? '')}{#if d.lines.length > 1}{' '}{t('held_more', { count: d.lines.length - 1 })}{/if}</span></span>
					<b class="tabular-nums">{money(d.total)}</b>
				</button>
			{/snippet}
		</PastList>
	{:else}
		<p class="max-w-3xl text-muted">{t('past_who')}</p>
		<Chips label={t('past_filter')} options={[['', t('past_all')], ['money', t('past_money')], ['stock', t('nav_stock')], ['products', t('products')], ['shop', t('past_shop')]]} bind:value={kind} pick={() => changes.start()} />
		<PastList pages={changes} label={t('past_changes')} none={t('past_none')} days>
			{#snippet row(c)}
				{const said = $derived(changeText(c))}
				<div class="flex gap-4 px-4 py-2.5"><span class="w-20 shrink-0 text-muted">{clockTime(c.at)}</span><span class="min-w-0 [overflow-wrap:anywhere]">{said.text}{#if said.note}<span class="block text-sm text-muted">{said.note}</span>{/if}</span></div>
			{/snippet}
		</PastList>
	{/if}
</Page>

{#snippet details()}
	<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
		<div><Button onclick={close}>{t('close')}</Button></div>
		{#if sale}<PastReceipt {sale} />
		{:else if cash}
			<div><h2 class="text-[1.375rem]">{t('cash_up')}</h2><span class="text-muted">{t('past_span', { from: fullDay(cash.check.since, true), to: fullDay(cash.at, true) })}</span></div>
			<Compared check={cash.check} counted={cash.counted} />
			{#if cash.note}<p><b>{t('past_note')}</b><br />{ltr(cash.note)}</p>{/if}
			<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted"><dt>{t('past_taken')}</dt><dd>{money(cash.counted - cash.left)}</dd><dt>{t('past_left')}</dt><dd>{money(cash.left)}</dd></dl>
		{:else if delivery}
			<div><h2 class="text-[1.375rem]">{ltr(delivery.supplier)}</h2>{#if delivery.invoice}<span class="block">{t('invoice_number')}: {ltr(delivery.invoice)}</span>{/if}<span class="block text-muted">{t('past_counted_on', { when: fullDay(delivery.counted_at) })}</span><span class="block text-muted">{t('past_approved_on', { when: fullDay(delivery.at) })}</span></div>
			<ul>
				{#each delivery.lines as l, i (i)}
					<li class="border-b border-line py-2.5"><span class="flex justify-between gap-3"><b class="min-w-0">{ltr(l.name)}</b><b class="shrink-0 tabular-nums">{money(l.cost * l.qty)}</b></span><span class="block text-muted">{ltr(l.qty)} × {unitLow(l.pack)}, {t('cost_each')}: {money(l.cost)}</span><span class="block text-muted">{t('batch')} {ltr(l.batch)}, {t('expires')} {month(l.expires)}</span></li>
				{/each}
			</ul>
			<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted"><dt>{t('total')}</dt><dd class="text-xl">{money(delivery.total)}</dd>{#if delivery.stated !== null}<dt>{t('past_invoice')}</dt><dd>{money(delivery.stated)}</dd>{/if}</dl>
		{/if}
	</div>
{/snippet}
