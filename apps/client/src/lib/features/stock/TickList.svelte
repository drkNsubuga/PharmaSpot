<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import type { SvelteSet } from 'svelte/reactivity';
	import { call } from '../../core.ts';
	import type { Product } from '../../bindings/Product.ts';
	import { attempt } from '../../problem.svelte.ts';
	import { t } from '../../text.svelte.ts';
	import { formName } from '../../units.ts';
	import Button from '../../ui/Button.svelte';
	import Note from '../../ui/Note.svelte';
	import SearchField from '../../ui/SearchField.svelte';
	import { fullName } from '../sell/sale.svelte.ts';

	/**
	 * Search, tick many products and change them together. `list` is what the search found, `shown` what the filters
	 * leave of it. `ticked` stays while somebody searches for the next ones.
	 */
	type Props = { list: Product[]; shown: Product[]; ticked: SvelteSet<string>; message: string; filters: Snippet; actions: Snippet; mark: Snippet<[Product]> };
	let { list = $bindable(), shown, ticked, message = $bindable(), filters, actions, mark }: Props = $props();

	/** A longer list would only be slow. Searching finds the rest, and "Tick all" ticks every one of them. */
	const ROWS = 200;
	let query = $state('');

	export async function load() {
		const typed = query;
		const found = (await attempt(() => call('stock_list', { query: typed }))) ?? [];
		if (typed === query) list = found;
	}
	onMount(load);
	function tick(id: string, on: boolean) {
		message = '';
		if (on) ticked.add(id);
		else ticked.delete(id);
	}
</script>

{#if message}<div class="max-w-3xl"><Note tone="good">{message}</Note></div>{/if}
<div class="flex max-w-3xl"><SearchField bind:value={query} label={t('stock_search')} oninput={load} onsubmit={load} /></div>
{@render filters()}
<div class="sticky top-0 z-1 flex max-w-3xl flex-wrap items-center gap-2 bg-bg py-2">
	<b role="status">{t('vat_ticked', { count: ticked.size })}</b>
	{@render actions()}
	<span class="ms-auto flex flex-wrap">{#if ticked.size}<Button kind="quiet" onclick={() => ticked.clear()}>{t('vat_untick')}</Button>{/if}<Button kind="quiet" disabled={!shown.length} onclick={() => shown.forEach((p) => tick(p.id, true))}>{t('vat_tick_all', { count: shown.length })}</Button></span>
</div>
{#if shown.length}
	<ul class="card max-w-3xl overflow-hidden" aria-label={t('products')}>
		{#each shown.slice(0, ROWS) as p (p.id)}
			<li class="border-b border-line last:border-b-0"><label class="flex min-h-13 cursor-pointer items-center gap-3.5 px-4 py-2 hover:bg-soft {ticked.has(p.id) ? 'bg-soft' : ''}"><input type="checkbox" checked={ticked.has(p.id)} onchange={(e) => tick(p.id, e.currentTarget.checked)} class="size-5 shrink-0 accent-fill" /><span class="min-w-0 flex-1"><b>{fullName(p)}</b> {formName(p.form)}</span>{@render mark(p)}</label></li>
		{/each}
	</ul>
	{#if shown.length > ROWS}<p class="text-muted">{t('and_more', { count: shown.length - ROWS })}</p>{/if}
{:else}<p class="px-5 py-9"><b>{t('nothing_here')}</b> {query || list.length ? t('nothing_here_help') : t('no_products_help')}</p>{/if}
