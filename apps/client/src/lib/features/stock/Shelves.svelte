<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { call } from '../../core.ts';
	import type { Product } from '../../bindings/Product.ts';
	import { ownerDid } from '../../owner.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import TickList from './TickList.svelte';

	let filter = $state<'all' | 'without'>('all');
	let list = $state<Product[]>([]);
	let message = $state('');
	let shelf = $state('');
	let ticks = $state<TickList>();
	const ticked = new SvelteSet<string>();
	const without = $derived(list.filter((p) => !p.shelf));
	const shown = $derived(filter === 'all' ? list : without);
	const known = $derived([...new Set(list.map((p) => p.shelf))].filter(Boolean).sort());

	async function save(e: SubmitEvent) {
		e.preventDefault();
		const count = ticked.size;
		if (!(await ownerDid(t('why_many'), () => call('products_shelf', { ids: [...ticked], shelf })))) return;
		ticked.clear();
		await ticks?.load();
		message = t('shelf_done', { shelf: ltr(shelf.trim()), count });
		shelf = '';
	}
</script>

<p class="max-w-3xl">{t('shelf_help')}</p>
<TickList bind:this={ticks} bind:list bind:message {shown} {ticked}>
	{#snippet filters()}<Chips label={t('show')} options={[['all', t('filter_all', { count: list.length })], ['without', t('shelf_without', { count: without.length })]]} bind:value={filter} />{/snippet}
	{#snippet actions()}
		<form onsubmit={save} class="flex items-center gap-2">
			<!-- Shelves that exist already are offered, so that nobody makes both "B3" and "b 3". -->
			<input class="field w-28!" aria-label={t('shelf')} placeholder={t('shelf')} list="shelves" bind:value={shelf} autocomplete="off" />
			<datalist id="shelves">{#each known as s (s)}<option value={s}></option>{/each}</datalist>
			<Button type="submit" disabled={!ticked.size || !shelf.trim()}>{t('save')}</Button>
		</form>
	{/snippet}
	{#snippet mark(p: Product)}<span class={p.shelf ? 'font-bold' : 'text-muted'}>{p.shelf ? ltr(p.shelf) : t('no_shelf')}</span>{/snippet}
</TickList>
