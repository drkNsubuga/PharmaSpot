<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import type { Difference } from '#lib/bindings/Difference.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { packs } from '#lib/features/stock/packs.ts';
	import { keepUnfinished, unfinished } from '#lib/draft.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { money } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import { unitLow } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Note from '#lib/ui/Note.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';
	import Page from '#lib/ui/Page.svelte';

	let all = $state<Product[]>([]);
	let shelf = $state('');
	/** `after`: what was sold later than this is not a mistake. `size`: of the pack that was counted. */
	interface Got { packs: string; loose: string; after: number; size: number }
	let got = $state<Record<string, Got>>({});
	let mark = 0;
	let ready = $state(false);
	let back = $state(false);
	let found = $state<Difference[] | null>(null);
	let reason = $state<string | null>(null);
	let done = $state(false);

	onMount(async () => {
		mark = (await attempt(() => call('stock_mark', {}))) ?? 0;
		all = (await attempt(() => call('stock_list', { query: '' }))) ?? [];
		const kept = unfinished<{ shelf: string; got: Record<string, Got> }>('count');
		const wanted = page.url.searchParams.get('shelf');
		shelf = [wanted, kept?.shelf].find((s) => s !== null && s !== undefined && shelves.some(([x]) => x === s)) ?? shelves[0]?.[0] ?? '';
		got = Object.fromEntries(all.map((p) => [p.id, blank(p)]));
		for (const p of all) {
			const before = kept?.got[p.id];
			if (before && before.size === got[p.id].size) [got[p.id], back] = [before, true];
		}
		ready = true;
	});
	const blank = (p: Product): Got => ({ packs: '', loose: '', after: 0, size: p.units[1]?.size ?? 1 });
	const some = (g?: Got) => !!g && (g.packs !== '' || g.loose !== '');
	$effect(() => {
		if (!ready) return;
		const counted = Object.entries($state.snapshot(got)).filter(([, g]) => some(g));
		keepUnfinished('count', counted.length ? { shelf, got: Object.fromEntries(counted) } : null);
	});
	/** The marker belongs to the moment somebody types. */
	function put(p: Product, what: 'packs' | 'loose', text: string) {
		got[p.id] = { ...got[p.id], [what]: only(text), after: mark };
	}
	function startAgain() {
		back = false;
		got = Object.fromEntries(all.map((p) => [p.id, blank(p)]));
	}
	const shelves = $derived([...new Set(all.map((p) => p.shelf))].sort().map((s) => [s, s ? ltr(s) : t('no_shelf')] as [string, string]));
	const here = $derived(all.filter((p) => p.shelf === shelf));
	let query = $state('');
	const shown = $derived(here.filter((p) => query.toLowerCase().split(/\s+/).every((w) => `${p.name} ${p.strength} ${p.brand}`.toLowerCase().includes(w))));
	const counted = $derived(here.filter((p) => some(got[p.id])));
	/** Only what was counted. The rest stays as it is, so a large shelf can be finished later. */
	const lines = $derived(counted.map((p) => ({ product_id: p.id, qty: Number(got[p.id]?.packs || 0) * (p.units[1]?.size ?? 1) + Number(got[p.id]?.loose || 0), after: got[p.id].after })));
	const wrong = $derived(found?.filter((d) => d.counted !== d.expected) ?? []);
	const find = (id: string) => here.find((p) => p.id === id)!;

	const compare = async () => (found = await attempt(() => call('count_compare', { lines })));
	async function apply() {
		const ok = await attempt(() => asOwner(t('why_count'), () => call('count_apply', { lines, reason: reason ?? '' })));
		if (!ok) return;
		done = true;
		for (const p of counted) got[p.id] = blank(p); // other shelves may still be unfinished
	}
	const only = (s: string) => s.replace(/\D/g, '').slice(0, 6);
</script>

<Page title={t('count_stock')} sub={found ? undefined : t('count_sub')}>
	{#if !found}
		<Chips label={t('shelf')} options={shelves} bind:value={shelf} />
		{#if here.length > 12}<div class="flex"><SearchField bind:value={query} label={t('stock_search')} /></div>{/if}
		{#if back}<Note action={t('draft_new')} onaction={startAgain}>{t('draft_back')}</Note>{:else}<Note>{t('count_help')}</Note>{/if}
		<div class="card overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col" class="w-[46%]">{t('on_shelf', { shelf: ltr(shelf || '–') })}</th><th scope="col">{t('full_packs')}</th><th scope="col">{t('loose')}</th></tr></thead>
				<tbody>
					{#each shown as p (p.id)}
						{const pack = $derived(p.units[1])}
						<tr>
							<th scope="row"><b>{fullName(p)}</b></th>
							<td data-label={t('full_packs')}>{#if pack && got[p.id]}<label class="flex items-center gap-2"><input class="field w-22 text-end font-bold" inputmode="numeric" aria-label={t('full_of', { name: fullName(p) })} bind:value={() => got[p.id].packs, (v) => put(p, 'packs', v)} />{t('pack_of', { pack: unitLow(pack.name), size: pack.size })}</label>{/if}</td>
							<td data-label={t('loose')}>{#if got[p.id]}<label class="flex items-center gap-2"><input class="field w-22 text-end font-bold" inputmode="numeric" aria-label={t('loose_of', { name: fullName(p) })} bind:value={() => got[p.id].loose, (v) => put(p, 'loose', v)} />{ltr(unitLow(p.units[0].name))}</label>{/if}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else}
		<Note tone={wrong.length ? 'info' : 'good'}>{wrong.length ? t('count_check_again') : t('count_all_right')}</Note>
		<div class="card overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col" class="w-[34%]">{t('product')}</th><th scope="col">{t('app_said')}</th><th scope="col">{t('counted')}</th><th scope="col">{t('value')}</th></tr></thead>
				<tbody>
					{#each found as d (d.product_id)}
						{const p = $derived(find(d.product_id))}
						<tr><th scope="row"><b>{fullName(p)}</b></th><td data-label={t('app_said')}>{packs(p, d.expected)}</td><td data-label={t('counted')}><b class={d.counted === d.expected ? 'text-good' : 'text-warn'}>{packs(p, d.counted)}</b></td><td data-label={t('value')}>{d.value ? money(d.value) : '–'}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if wrong.length}<b>{t('why_differ')}</b><Chips label={t('why_differ')} options={[['Older counting mistakes', t('reason_older')], ['Damaged', t('reason_damaged')], ['Missing', t('reason_missing')], ['Not sure', t('reason_unsure')]]} bind:value={reason} />{/if}
	{/if}
	{#snippet side()}
		{#if done}
			<Done tag={t('stock_corrected')} big={t('shelf_right', { shelf: ltr(shelf || '–') })}>{#snippet actions()}<Button kind="main" href="/stock">{t('back_to_stock')}</Button>{/snippet}</Done>
		{:else}
			<div class="flex flex-1 flex-col gap-3.5 p-5 md:p-6">
				{#if !found}
					<h2>{t('counted_of', { done: counted.length, all: here.length })}</h2>
					<p class="text-muted">{t('count_hidden')}</p>
					{#if counted.length && counted.length < here.length}<p>{t('count_rest', { count: here.length - counted.length })}</p>{/if}
					<Button kind="main" class="mt-auto" disabled={!counted.length} onclick={compare}>{t('finish_compare')}</Button>
				{:else}
					<h2>{t('count_found')}</h2>
					<div class="flex justify-between"><span class="text-muted">{t('correct')}</span><b>{found.length - wrong.length}</b></div>
					<div class="flex justify-between"><span class="text-muted">{t('different')}</span><b>{wrong.length}</b></div>
					<div class="mt-auto flex flex-col gap-2.5"><Button kind="main" disabled={wrong.length > 0 && !reason} onclick={apply}>{t('correct_stock')}</Button><Button onclick={() => (found = null)}>{t('count_again')}</Button></div>
				{/if}
			</div>
		{/if}
	{/snippet}
</Page>
