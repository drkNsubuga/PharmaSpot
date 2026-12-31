<script lang="ts">
	import { onMount } from 'svelte';
	import type { PastSale } from '../../bindings/PastSale.ts';
	import type { PastTotals } from '../../bindings/PastTotals.ts';
	import { call } from '../../core.ts';
	import { app, clockTime, fullDay, money } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import { methodName } from '../../units.ts';
	import { asked, leaveIfRefused, Pages } from './pages.svelte.ts';
	import PastList from './PastList.svelte';
	let { open, chosen }: { open: (sale: string) => void; chosen?: string } = $props();

	const PERIODS = ['today', 'yesterday', 'week', 'month', 'dates'] as const;
	let period = $state<(typeof PERIODS)[number]>('today');
	let [from, to] = $state(['', '']);
	let sums = $state<PastTotals | null>(null);
	const sales = new Pages<PastSale>((after) => call('past_sales', { from: sums!.from, to: sums!.to, after }));

	let turn = 0;
	async function show() {
		const mine = ++turn;
		sums = null;
		const got = await asked(() => call('past_totals', { period, from, to }));
		if (mine !== turn) return;
		if (!got) return leaveIfRefused();
		[sums, from, to] = [got, got.from, got.to];
		await sales.start();
	}
	onMount(show);
	/** The boxes for the dates begin with the days that were shown before. */
	const pick = () => period !== 'dates' && show();
</script>

<Chips label={t('past_period')} options={PERIODS.map((p) => [p, t(`past_${p}`)])} bind:value={period} {pick} />
{#if period === 'dates'}
	<form class="flex flex-wrap items-end gap-3" onsubmit={(e) => { e.preventDefault(); show(); }}>
		<label class="flex flex-col gap-1"><span class="font-semibold">{t('past_from')}</span><input type="date" class="field w-44" bind:value={from} /></label>
		<label class="flex flex-col gap-1"><span class="font-semibold">{t('past_to')}</span><input type="date" class="field w-44" bind:value={to} /></label>
		<Button type="submit">{t('show')}</Button>
	</form>
{/if}
{#if sums}
	<section class="card flex max-w-4xl flex-col gap-4 p-5" aria-labelledby="days">
		<h2 id="days">{sums.from === sums.to ? fullDay(sums.from_at) : t('past_span', { from: fullDay(sums.from_at), to: fullDay(sums.to_at) })}</h2>
		<div class="flex flex-wrap gap-x-14 gap-y-5 tabular-nums">
			<dl class="grid min-w-0 grow basis-64 grid-cols-[1fr_auto] gap-y-1.5 [&_dd]:ps-4 [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted">
				<dt>{t('past_gross')}</dt><dd>{money(sums.gross)}</dd>
				<dt>{t('past_discounts')}</dt><dd>{money(-sums.discounts)}</dd>
				<dt>{t('refunds')}</dt><dd>{money(-sums.refunds)}</dd>
				<dt class="border-t border-line pt-1.5 font-bold text-ink!">{t('sales')}</dt><dd class="border-t border-line pt-1.5 text-xl">{money(sums.sales)}</dd>
				{#if app.shop?.vat_rate || sums.vat}<dt>{t('past_vat')}</dt><dd>{money(sums.vat)}</dd>{/if}
				<dt>{t('customers')}</dt><dd>{ltr(sums.customers)}</dd>
			</dl>
			{#if sums.paid.length}
				<div class="min-w-0 grow basis-56"><h3 class="mb-1.5 font-bold">{t('how_paid_report')}</h3>
					<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1.5 [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted">{#each sums.paid as p (p.method)}<dt>{methodName(p.method)}</dt><dd>{money(p.amount)}</dd>{/each}</dl>
				</div>
			{/if}
		</div>
		{#if sums.refunds}<p class="text-sm text-muted">{t('past_refund_days')}</p>{/if}
	</section>
	<PastList pages={sales} label={t('sales')} none={t('past_none_days')} days={sums.from !== sums.to}>
		{#snippet row(s)}
			<button type="button" onclick={() => open(s.sale_id)} aria-pressed={s.sale_id === chosen} class="flex min-h-14 w-full flex-wrap items-center gap-x-4 px-4 py-2 text-start hover:bg-soft {s.sale_id === chosen ? 'bg-soft' : ''}">
				<span class="w-20 text-muted">{clockTime(s.at)}</span>
				<span class="min-w-0 flex-1 basis-40"><b>{ltr(s.number)}</b>{#if s.refund}<b class="ms-2 text-warn">{t('refund')}</b>{/if}<br /><span class="text-sm text-muted">{ltr(s.first)}{#if s.lines > 1}{' '}{t('held_more', { count: s.lines - 1 })}{/if}</span></span>
				<span class="text-end"><b class="tabular-nums">{money(s.amount)}</b><br /><span class="text-sm text-muted">{s.refunded ? t('refunded', { money: money(s.refunded) }) : s.methods.map(methodName).join(' + ')}</span></span>
			</button>
		{/snippet}
	</PastList>
{/if}
