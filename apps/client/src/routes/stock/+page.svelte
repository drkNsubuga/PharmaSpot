<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import type { StockDetail } from '#lib/bindings/StockDetail.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import ThrowAway from '#lib/features/stock/ThrowAway.svelte';
	import { packs } from '#lib/features/stock/packs.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { month, shortDay } from '#lib/shop.svelte.ts';
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Page from '#lib/ui/Page.svelte';
	import Picture from '#lib/ui/Picture.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';
	import Tag from '#lib/ui/Tag.svelte';

	let query = $state('');
	let filter = $state('all');
	let list = $state<Product[]>([]);
	let detail = $state<StockDetail | null>(null);
	let throwing = $state('');
	let panel = $state<HTMLElement>();

	const NOTES: Record<string, Key> = { expired: 'alert_expired', damaged: 'reason_damaged', recalled: 'recalled' };
	const filters = ['expired', 'soon', 'zero', 'low', 'recount'] as const;
	const shown = $derived(filter === 'all' ? list : list.filter((p) => p.alert === filter));
	const options = $derived<[string, string][]>([['all', t('filter_all', { count: list.length })], ...filters.map((f) => [f, t(`filter_${f}`, { count: list.filter((p) => p.alert === f).length })] as [string, string])]);

	const load = async () => (list = (await attempt(() => call('stock_list', { query }))) ?? []);
	async function open(p: Product, scroll = true) {
		throwing = '';
		detail = await attempt(() => call('stock_detail', { id: p.id }));
		// On a phone the details are below the list, where nobody would notice them.
		if (scroll && !matchMedia('(min-width: 760px)').matches) requestAnimationFrame(() => panel?.scrollIntoView());
	}
	onMount(async () => {
		await load();
		const wanted = page.url.searchParams.get('filter');
		if (filters.some((f) => f === wanted)) filter = wanted!;
		const first = list.find((p) => p.id === page.url.searchParams.get('id')) ?? shown[0];
		if (first) open(first, false);
	});
</script>

<Page title={t('nav_stock')} sideLabel={t('details')}>
	{#snippet tools()}<Button href="/stock/count">{t('count_stock')}</Button><Button href="/stock/product">{t('add_product')}</Button>{/snippet}
	<div class="flex"><SearchField bind:value={query} label={t('stock_search')} oninput={load} onsubmit={load} /></div>
	<Chips label={t('show')} {options} bind:value={filter} pick={(f) => { const p = list.find((x) => f === 'all' || x.alert === f); if (p) open(p, false); }} />
	<div class="card overflow-x-auto">
		<table class="rows">
			<thead><tr><th scope="col" class="w-[46%]">{t('product')}</th><th scope="col">{t('in_stock')}</th><th scope="col">{t('next_expiry')}</th><th scope="col">{t('shelf')}</th></tr></thead>
			<tbody>
				{#each shown as p (p.id)}
					<tr class={detail?.product.id === p.id ? 'bg-soft' : ''}>
						<th scope="row"><button type="button" aria-pressed={detail?.product.id === p.id} onclick={() => open(p)} class="-ms-2.5 flex min-h-11 w-full flex-wrap items-center gap-x-2 rounded-[0.625rem] px-2.5 text-start"><b>{fullName(p)}</b> {p.form} <Tag product={p} /></button></th>
						<td data-label={t('in_stock')}>{packs(p, p.stock)}</td><td data-label={t('next_expiry')}>{month(p.expires)}</td><td data-label={t('shelf')}>{ltr(p.shelf || '–')}</td>
					</tr>
				{/each}
			</tbody>
		</table>
		{#if !shown.length}<p class="px-5 py-9 text-center"><b>{t('nothing_here')}</b> {list.length ? t('nothing_here_help') : t('no_products_help')}</p>{/if}
	</div>
	{#snippet side()}
		<div bind:this={panel} class="flex flex-1 flex-col gap-5 p-5 md:p-6">
			{#if detail}
				{const p = $derived(detail.product)}
				<Picture product={p} name={t('picture_of', { name: fullName(p) })} class="h-40 w-full" />
				<div><h2 class="text-[1.375rem]">{fullName(p)}</h2><span class="text-muted">{p.form}, {t('shelf')} {ltr(p.shelf || '–')}</span></div>
				{#if p.alert}<div class="note {p.alert === 'expired' ? 'bg-bad-bg text-bad' : 'bg-warn-bg text-warn'}">{t(`advice_${p.alert}` as Key)}</div>{/if}
				<section class="flex flex-col gap-1"><h3 class="font-bold">{t('batches')}</h3>
					{#each detail.batches as b (b.id)}<div class="flex gap-3 border-b border-line py-2"><b class="flex-1">{b.code ? ltr(b.code) : t('batch_unknown')}</b><span class="flex-1 {b.expired ? 'font-bold text-bad' : ''}">{month(b.expires)}</span><span class="flex-1 text-end">{packs(p, b.qty)}</span></div>
						{#if throwing === b.id}<ThrowAway product={p} batch={b} close={() => (throwing = '')} done={async () => { await load(); await open(p, false); }} />
						{:else if b.qty > 0}<Button kind={b.expired ? 'plain' : 'quiet'} class="self-end" aria-label={t('throw_batch', { batch: b.code ? ltr(b.code) : t('batch_unknown') })} onclick={() => (throwing = b.id)}>{t('throw_away')}…</Button>{/if}{:else}<p class="text-muted">{t('no_batches')}</p>{/each}
				</section>
				<section class="flex flex-col gap-1"><h3 class="font-bold">{t('what_changed')}</h3>
					{#each detail.movements as m, i (i)}<div class="flex gap-3 border-b border-line py-2"><span class="w-16 shrink-0 text-muted">{shortDay(m.at)}</span><span class="flex-1">{t(`move_${m.kind}` as Key)}{m.note ? `: ${m.kind === 'disposal' ? t(NOTES[m.note] ?? 'move_disposal').toLowerCase() : m.note}` : ''}</span><b class="text-end">{m.qty > 0 ? '+' : '−'}{packs(p, Math.abs(m.qty))}</b></div>{/each}
				</section>
				<div class="mt-auto"><Button href="/stock/product?id={p.id}" class="w-full">{t('edit')}</Button></div>
			{/if}
		</div>
	{/snippet}
</Page>
