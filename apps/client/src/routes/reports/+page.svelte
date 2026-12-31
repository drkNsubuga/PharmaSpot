<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { Today } from '#lib/bindings/Today.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { asOwner, lockOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { longDay, money, shortDay } from '#lib/shop.svelte.ts';
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let r = $state<Today | null>(null);
	onMount(async () => {
		r = await attempt(() => asOwner(t('why_reports'), () => call('report_today', {})));
		if (!r) goto('/');
	});
	const top = $derived(Math.max(1, ...(r?.week.map((d) => d.sales) ?? [])));
	const colour: Record<string, string> = { cash: 'bg-brand', mobile: 'bg-accent', card: 'bg-edge' };
	const names: Record<string, Key> = { cash: 'cash', mobile: 'mobile_money', card: 'card' };
	const leave = async () => {
		await lockOwner();
		goto('/');
	};
</script>

<Page title={r ? longDay(r.at) : t('nav_reports')}>
	{#snippet tools()}{#if r}<Button onclick={leave}>{t('lock_now')}</Button>{/if}{/snippet}
	{#if r}
		<dl class="flex flex-wrap items-end gap-x-14 gap-y-4 tabular-nums [&_dt]:text-muted [&_dd]:text-[1.75rem] [&_dd]:font-bold">
			<div><dt>{t('sales')}</dt><dd class="text-5xl! leading-tight tracking-tight">{money(r.sales)}</dd></div>
			<div><dt>{t('profit', { percent: r.sales ? Math.round((r.profit / r.sales) * 100) : 0 })}</dt><dd>{money(r.profit)}</dd></div>
			<div><dt>{t('customers')}</dt><dd>{ltr(r.customers)}</dd></div>
		</dl>
		{#if r.unknown_cost}<Note tone="warn">{t('cost_unknown', { count: r.unknown_cost })}</Note>{/if}
		<div class="flex flex-wrap gap-9">
			<section class="flex min-w-0 grow-3 basis-80 flex-col gap-3"><h2>{t('last_days')}</h2>
				<ol class="flex h-56 items-end gap-2">
					{#each r.week as d, i (d.at)}<li class="flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1"><b class="text-xs tabular-nums md:text-sm">{ltr(d.sales >= 10000 ? `${Math.round(d.sales / 1000)}k` : d.sales)}</b><span class="w-full rounded-t-lg {i === 6 ? 'bg-brand' : 'bg-edge/50'}" style:height="{Math.max(1, (d.sales / top) * 72)}%"></span><span class="text-xs text-muted md:text-sm">{shortDay(d.at)}</span></li>{/each}
				</ol>
			</section>
			<section class="flex min-w-0 grow-2 basis-64 flex-col gap-3"><h2>{t('how_paid_report')}</h2>
				<div class="flex h-5 gap-0.5 overflow-hidden rounded-lg" aria-hidden="true">{#each r.paid.filter((p) => p.amount > 0) as p (p.method)}<span class={colour[p.method]} style:flex-grow={p.amount}></span>{/each}</div>
				{#each r.paid as p (p.method)}<div class="flex items-center gap-2.5"><span class="size-3.5 rounded {colour[p.method]}" aria-hidden="true"></span><span class="flex-1">{t(names[p.method])}</span><b class="tabular-nums">{money(p.amount)}</b></div>{:else}<p class="text-muted">{t('nothing_sold')}</p>{/each}
			</section>
		</div>
		<section class="flex flex-col gap-2"><h2>{t('attention')}</h2>
			{#if r.deliveries_waiting}<a href="/receive" class="card px-4 py-3 font-semibold text-brand">{t('deliveries_waiting', { count: r.deliveries_waiting })}</a>{/if}
			{#each r.attention as p (p.id)}<a href="/stock?id={p.id}" class="card flex flex-wrap gap-x-3 px-4 py-3"><b>{fullName(p)}</b><span>{t(`advice_${p.alert}` as Key)}</span></a>{/each}
			{#if !r.attention.length && !r.deliveries_waiting}<p class="text-muted">{t('all_fine')}</p>{/if}
		</section>
	{/if}
</Page>
