<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import TickList from '#lib/features/stock/TickList.svelte';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import { app } from '#lib/shop.svelte.ts';
	import { t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let open = $state(false);
	let filter = $state<'all' | 'yes' | 'no'>('all');
	let list = $state<Product[]>([]);
	let message = $state('');
	let ticks = $state<TickList>();
	const ticked = new SvelteSet<string>();
	const having = (vat: boolean) => list.filter((p) => p.vat === vat);
	const shown = $derived(filter === 'all' ? list : having(filter === 'yes'));

	onMount(async () => {
		open = await ownerDid(t('why_vat'));
		if (!open) goto('/more');
	});
	async function save(vat: boolean) {
		const count = ticked.size;
		if (!(await ownerDid(t('why_vat'), () => call('products_vat', { ids: [...ticked], vat })))) return;
		ticked.clear();
		await ticks?.load();
		message = t('vat_done', { mark: t(vat ? 'vat_yes' : 'vat_no'), count });
	}
</script>

<Page title={t('vat_products')}>
	{#if open && !app.shop?.vat_rate}
		<div class="max-w-3xl"><Note action={t('settings')} onaction={() => goto('/more/settings')}>{t('vat_is_off')}</Note></div>
	{:else if open}
		<p class="max-w-3xl">{t('vat_products_help')}</p>
		<TickList bind:this={ticks} bind:list bind:message {shown} {ticked}>
			{#snippet filters()}<Chips label={t('show')} options={[['all', t('filter_all', { count: list.length })], ['yes', t('vat_count_yes', { count: having(true).length })], ['no', t('vat_count_no', { count: having(false).length })]]} bind:value={filter} />{/snippet}
			{#snippet actions()}
				<Button disabled={!ticked.size} onclick={() => save(true)}>{t('vat_yes')}</Button>
				<Button disabled={!ticked.size} onclick={() => save(false)}>{t('vat_no')}</Button>
			{/snippet}
			{#snippet mark(p: Product)}<span class={p.vat ? 'font-bold text-brand' : 'text-muted'}>{t(p.vat ? 'vat_yes' : 'vat_no')}</span>{/snippet}
		</TickList>
	{/if}
</Page>
