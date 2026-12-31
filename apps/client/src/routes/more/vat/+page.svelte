<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app } from '#lib/shop.svelte.ts';
	import { t } from '#lib/text.svelte.ts';
	import { formName } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';

	/** A longer list would only be slow. Searching finds the rest, and "Tick all" ticks every one of them. */
	const ROWS = 200;
	let open = $state(false);
	let query = $state('');
	let filter = $state<'all' | 'yes' | 'no'>('all');
	let list = $state<Product[]>([]);
	let message = $state('');
	/** Stays while somebody searches for the next ones. */
	const ticked = new SvelteSet<string>();
	const having = (vat: boolean) => list.filter((p) => p.vat === vat);
	const shown = $derived(filter === 'all' ? list : having(filter === 'yes'));

	async function load() {
		const typed = query;
		const found = (await attempt(() => call('stock_list', { query: typed }))) ?? [];
		if (typed === query) list = found;
	}
	onMount(async () => {
		open = await ownerDid(t('why_vat'));
		if (!open) return goto('/more');
		if (app.shop?.vat_rate) await load();
	});
	function tick(id: string, on: boolean) {
		message = '';
		if (on) ticked.add(id);
		else ticked.delete(id);
	}
	async function mark(vat: boolean) {
		const count = ticked.size;
		if (!(await ownerDid(t('why_vat'), () => call('products_vat', { ids: [...ticked], vat })))) return;
		ticked.clear();
		await load();
		message = t('vat_done', { mark: t(vat ? 'vat_yes' : 'vat_no'), count });
	}
</script>

<Page title={t('vat_products')}>
	{#if open && !app.shop?.vat_rate}
		<div class="max-w-3xl"><Note action={t('settings')} onaction={() => goto('/more/settings')}>{t('vat_is_off')}</Note></div>
	{:else if open}
		<p class="max-w-3xl">{t('vat_products_help')}</p>
		{#if message}<div class="max-w-3xl"><Note tone="good">{message}</Note></div>{/if}
		<div class="flex max-w-3xl"><SearchField bind:value={query} label={t('stock_search')} oninput={load} onsubmit={load} /></div>
		<Chips label={t('show')} options={[['all', t('filter_all', { count: list.length })], ['yes', t('vat_count_yes', { count: having(true).length })], ['no', t('vat_count_no', { count: having(false).length })]]} bind:value={filter} />
		<div class="sticky top-0 z-1 flex max-w-3xl flex-wrap items-center gap-2 bg-bg py-2">
			<b role="status">{t('vat_ticked', { count: ticked.size })}</b>
			<Button disabled={!ticked.size} onclick={() => mark(true)}>{t('vat_yes')}</Button>
			<Button disabled={!ticked.size} onclick={() => mark(false)}>{t('vat_no')}</Button>
			<span class="ms-auto flex flex-wrap">{#if ticked.size}<Button kind="quiet" onclick={() => ticked.clear()}>{t('vat_untick')}</Button>{/if}<Button kind="quiet" disabled={!shown.length} onclick={() => shown.forEach((p) => tick(p.id, true))}>{t('vat_tick_all', { count: shown.length })}</Button></span>
		</div>
		{#if shown.length}
			<ul class="card max-w-3xl overflow-hidden" aria-label={t('products')}>
				{#each shown.slice(0, ROWS) as p (p.id)}
					<li class="border-b border-line last:border-b-0"><label class="flex min-h-13 cursor-pointer items-center gap-3.5 px-4 py-2 hover:bg-soft {ticked.has(p.id) ? 'bg-soft' : ''}"><input type="checkbox" checked={ticked.has(p.id)} onchange={(e) => tick(p.id, e.currentTarget.checked)} class="size-5 shrink-0 accent-fill" /><span class="min-w-0 flex-1"><b>{fullName(p)}</b> {formName(p.form)}</span><span class={p.vat ? 'font-bold text-brand' : 'text-muted'}>{t(p.vat ? 'vat_yes' : 'vat_no')}</span></label></li>
				{/each}
			</ul>
			{#if shown.length > ROWS}<p class="text-muted">{t('and_more', { count: shown.length - ROWS })}</p>{/if}
		{:else}<p class="px-5 py-9"><b>{t('nothing_here')}</b> {query || list.length ? t('nothing_here_help') : t('no_products_help')}</p>{/if}
	{/if}
</Page>
