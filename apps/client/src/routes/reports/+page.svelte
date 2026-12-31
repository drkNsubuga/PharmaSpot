<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { Today } from '#lib/bindings/Today.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { asOwner, lockOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, longDay, money, shortDay } from '#lib/shop.svelte.ts';
	import { expiresIn, locale, ltr, t, type Key } from '#lib/text.svelte.ts';
	import { unitLow } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Icon, { type IconName } from '#lib/ui/Icon.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import { version } from '#lib/version.svelte.ts';

	let r = $state<Today | null>(null);
	onMount(async () => {
		r = await attempt(() => asOwner(t('why_reports'), () => call('report_today', {})));
		if (!r) goto('/');
	});
	const top = $derived(Math.max(1, ...(r?.week.map((d) => d.sales) ?? [])));
	const colour: Record<string, string> = { cash: 'bg-fill', mobile: 'bg-fill-2', card: 'bg-edge' };
	const names: Record<string, Key> = { cash: 'cash', mobile: 'mobile_money', card: 'card' };
	const weekday = (at: number) => new Date(at).toLocaleDateString(locale(), { weekday: 'long', timeZone: app.shop?.time_zone });
	const leave = async () => {
		await lockOwner();
		goto('/');
	};

	interface Job { icon: IconName; urgent?: boolean; title: string; text: string; action: string; href: string }
	/** What to do next, most urgent first. Long lists are shortened: three finished jobs feel better than thirty open ones. */
	const jobs = $derived.by(() => {
		if (!r) return [];
		const list: Job[] = [];
		const some = <T,>(all: T[], filter: string, one: (x: T) => Job) => {
			list.push(...all.slice(0, 3).map(one));
			if (all.length > 3) list.push({ icon: 'stock', title: t('and_more', { count: all.length - 3 }), text: t(`filter_${filter}` as Key, { count: all.length }), action: t('job_see'), href: `/stock?filter=${filter}` });
		};
		const shelf = (s: string) => (s ? t('on_shelf', { shelf: ltr(s) }) : '');
		list.push(...r.recalled.map((p) => ({ icon: 'stop' as IconName, urgent: true, title: fullName(p), text: [t('job_recalled', { batch: ltr(p.recalled_batches) }), p.shelf ? t('on_shelf', { shelf: ltr(p.shelf) }) : ''].filter(Boolean).join(' · '), action: t('job_see'), href: `/more/recall?product=${p.id}&batch=${encodeURIComponent(p.recalled_batches.split(', ')[0])}` })));
		if (r.cash_waiting) list.push({ icon: 'cash', title: t('cash_waiting', { count: ltr(r.cash_waiting) }), text: t('job_cash'), action: t('cash_compare'), href: '/more/cash/waiting' });
		if (r.deliveries_waiting) list.push({ icon: 'purchases', title: t('deliveries_waiting', { count: r.deliveries_waiting }), text: t('job_delivery'), action: t('job_check'), href: '/receive' });
		some(r.expired, 'expired', (e) => ({ icon: 'stop', urgent: true, title: ltr(e.name), text: [t('job_expired'), shelf(e.shelf)].filter(Boolean).join(' · '), action: t('throw_away'), href: `/stock?id=${e.product_id}` }));
		list.push(...r.new_products.slice(0, 3).map((p) => ({ icon: 'stock' as IconName, title: ltr(p.name), text: t('job_new', { money: money(p.price), unit: unitLow(p.unit) }), action: t('job_check'), href: `/stock?filter=new&id=${p.product_id}` })));
		if (r.new_products.length > 3) list.push({ icon: 'stock', title: t('and_more', { count: r.new_products.length - 3 }), text: t('filter_new', { count: r.new_products.length }), action: t('job_check'), href: '/stock?filter=new' });
		const of = (alert: string) => r!.attention.filter((p) => p.alert === alert);
		some(of('recount'), 'recount', (p) => ({ icon: 'count', title: fullName(p), text: t('job_recount'), action: t('job_count'), href: `/stock/count?shelf=${encodeURIComponent(p.shelf)}` }));
		some(of('soon'), 'soon', (p) => ({ icon: 'warn', title: fullName(p), text: [expiresIn(p.months_left ?? 0), t('job_soon')].join('. '), action: t('job_see'), href: `/stock?id=${p.id}` }));
		const [low, zero] = [of('low').length, of('zero').length];
		if (low) list.push({ icon: 'stock', title: t('job_low', { count: low }), text: t('job_low_help'), action: t('job_see'), href: '/stock?filter=low' });
		if (zero) list.push({ icon: 'stock', title: t('job_zero', { count: zero }), text: t('job_zero_help'), action: t('job_see'), href: '/stock?filter=zero' });
		if (r.shelf) list.push({ icon: 'count', title: t('job_shelf', { shelf: ltr(r.shelf.shelf) }), text: t('job_shelf_help', { count: r.shelf.days }), action: t('job_count'), href: `/stock/count?shelf=${encodeURIComponent(r.shelf.shelf)}` });
		const outside = r.copy_outside_days;
		if (outside === null || outside > 7) list.push({ icon: 'backup', urgent: outside !== null, title: t(outside === null ? 'job_outside' : 'job_outside_old', { count: outside ?? 0 }), text: t('job_outside_help'), action: t('job_see'), href: '/more/backup' });
		if (version.next) list.push({ icon: 'help', title: t('version_new', { version: ltr(version.next) }), text: t('version_new_help'), action: t('job_see'), href: '/more/help' });
		return list;
	});
	const change = $derived(r && r.last_week !== null ? r.sales - r.last_week : null);
</script>

<Page title={r ? longDay(r.at) : t('nav_reports')}>
	{#snippet tools()}{#if r}
		<a href="/more/backup" class="inline-flex min-h-11 items-center gap-1.5 rounded-full px-4 font-semibold {r.backup_today ? 'bg-good-bg text-good' : 'bg-warn-bg text-warn'}"><Icon name={r.backup_today ? 'tick' : 'warn'} small />{r.backup_today ? t('backup_made', { time: ltr(`${r.backup.slice(11, 13)}:${r.backup.slice(13, 15)}`) }) : t('backup_missing')}</a>
		<Button onclick={leave}>{t('lock_now')}</Button>
	{/if}{/snippet}
	{#if r}
		<dl class="flex flex-wrap items-end gap-x-14 gap-y-4 tabular-nums [&_dt]:text-muted [&_dd]:text-[1.75rem] [&_dd]:font-bold">
			<div>
				<dt>{t('sales')}</dt><dd class="text-5xl! leading-tight tracking-tight">{money(r.sales)}</dd>
				{#if change !== null}<dd class="text-base! {change > 0 ? 'text-good' : 'font-semibold! text-muted'}">{change === 0 ? t('same_as_last', { day: weekday(r.at) }) : t(change > 0 ? 'more_than_last' : 'less_than_last', { money: money(Math.abs(change)), day: weekday(r.at) })}</dd>{/if}
			</div>
			<div><dt>{t('profit', { percent: r.sales ? Math.round((r.profit / r.sales) * 100) : 0 })}</dt><dd>{money(r.profit)}</dd></div>
			{#if app.shop?.vat_rate || r.vat}<div><dt>{t('vat_day')}</dt><dd>{money(r.vat)}</dd></div>{/if}
			<div><dt>{t('customers')}</dt><dd>{ltr(r.customers)}</dd></div>
		</dl>
		{#if r.unknown_cost}<Note tone="warn">{t('cost_unknown', { count: r.unknown_cost })}</Note>{/if}
		{#if r.paid_out}<Note action={t('job_see')} onaction={() => goto('/more/drawer')}>{t('paid_out', { money: money(r.paid_out) })}</Note>{/if}
		{#if r.in_time}<Note tone="good" title={t('sold_in_time', { money: money(r.in_time) })}>{t('sold_in_time_help')}</Note>{/if}

		<section class="flex flex-col gap-2" aria-labelledby="jobs"><h2 id="jobs">{t('for_tomorrow')}</h2>
			<ul class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,26rem),1fr))] gap-2">
				{#each jobs as j (j.href + j.title)}
					<li class="card flex items-center gap-3 px-4 py-2.5"><span class={j.urgent ? 'text-bad' : 'text-brand'}><Icon name={j.icon} /></span><div class="min-w-0 flex-1"><b>{j.title}</b><br /><span class="text-muted">{j.text}</span></div><Button href={j.href} aria-label="{j.action}: {j.title}">{j.action}</Button></li>
				{/each}
			</ul>
			{#if !jobs.length}<p class="note flex items-center gap-2 bg-good-bg font-semibold text-good"><Icon name="tick" />{t('all_fine')}</p>{/if}
		</section>

		<div class="flex flex-wrap gap-9">
			<section class="flex min-w-0 grow-3 basis-80 flex-col gap-3"><h2>{t('last_days')}</h2>
				<ol class="flex h-56 items-end gap-2">
					{#each r.week as d, i (d.at)}<li class="flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1"><b class="text-xs tabular-nums md:text-sm">{ltr(d.sales >= 10000 ? `${Math.round(d.sales / 1000)}k` : d.sales)}</b><span class="w-full rounded-t-lg {i === 6 ? 'bg-fill' : 'bg-edge/50'}" style:height="{Math.max(1, (d.sales / top) * 72)}%"></span><span class="text-xs text-muted md:text-sm">{shortDay(d.at)}</span></li>{/each}
				</ol>
			</section>
			<div class="flex min-w-0 grow-2 basis-64 flex-col gap-7">
				<section class="flex flex-col gap-3"><h2>{t('how_paid_report')}</h2>
					<div class="flex h-5 gap-0.5 overflow-hidden rounded-lg" aria-hidden="true">{#each r.paid.filter((p) => p.amount > 0) as p (p.method)}<span class={colour[p.method]} style:flex-grow={p.amount}></span>{/each}</div>
					{#each r.paid as p (p.method)}<div class="flex items-center gap-2.5"><span class="size-3.5 rounded {colour[p.method]}" aria-hidden="true"></span><span class="flex-1">{t(names[p.method])}</span><b class="tabular-nums">{money(p.amount)}</b></div>{:else}<p class="text-muted">{t('nothing_sold')}</p>{/each}
				</section>
				{#if r.best.length}<section class="flex flex-col gap-2"><h2>{t('best_today')}</h2>
					<ol class="flex flex-col gap-1.5">{#each r.best as b (b.product_id)}<li class="flex justify-between gap-3"><span class="min-w-0">{ltr(b.name)}</span><b class="shrink-0 tabular-nums">{money(b.total)}</b></li>{/each}</ol>
				</section>{/if}
				{#if r.lost}<p class="text-muted">{t('lost_month', { money: money(r.lost) })}</p>{/if}
			</div>
		</div>
	{/if}
</Page>
