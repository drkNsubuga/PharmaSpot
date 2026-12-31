<script lang="ts">
	import { onMount } from 'svelte';
	import { replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import type { Recall } from '#lib/bindings/Recall.ts';
	import type { RecallMatch } from '#lib/bindings/RecallMatch.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { packs } from '#lib/features/stock/packs.ts';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, clockTime, fullDay, month } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';

	let code = $state('');
	let found = $state<RecallMatch[]>([]);
	/** Without a text, the list shows what is recalled now. */
	let searched = $state('');
	let open = $state<Recall | null>(null);
	let copied = $state(false);

	async function find() {
		const typed = code;
		const list = (await attempt(() => call('recall_find', { code: typed }))) ?? [];
		if (typed === code) [found, searched] = [list, typed.trim()];
	}
	async function show(product: string, batch: string) {
		copied = false;
		open = await attempt(() => call('recall', { product, code: batch }));
	}
	onMount(async () => {
		const [product, batch] = ['product', 'batch'].map((n) => page.url.searchParams.get(n));
		if (product && batch) await show(product, batch);
		await find();
	});
	async function stop(r: Recall) {
		await attempt(() => call('recall_start', { product: r.product.id, code: r.code }));
		await show(r.product.id, r.code);
	}
	async function lift(r: Recall) {
		if (await ownerDid(t('why_recall'), () => call('recall_lift', { product: r.product.id, code: r.code }))) await show(r.product.id, r.code);
	}
	async function back() {
		open = null;
		replaceState('/more/recall', {});
		await find();
	}
	/** For a letter, a spreadsheet or the authority. The invisible direction marks would only disturb there. */
	async function copy(r: Recall) {
		const lines = [
			[app.shop?.name, t('recall'), fullName(r.product), `${t('batch')} ${r.code}`].join(', '),
			[t('receipt'), t('recall_date'), t('how_many'), t('transaction_id')].join('\t'),
			...r.sales.map((s) => [s.number, `${fullDay(s.at)}, ${clockTime(s.at)}`, packs(r.product, s.qty), s.reference].join('\t'))
		];
		await navigator.clipboard.writeText(lines.join('\n').replace(/[\u2066-\u2069]/g, '')).then(() => (copied = true), () => {});
	}
</script>

<Page title={t('recall')}>
	{#if open}
		{const r = $derived(open)}
		<div class="flex max-w-3xl flex-col gap-3.5">
			<div class="flex flex-wrap items-center gap-3"><h2 class="me-auto text-[1.375rem]">{fullName(r.product)}, {t('batch')} {ltr(r.code)}</h2><Button onclick={back}>{t('back')}</Button></div>
			{#if r.at}<Note tone="bad" title={t('recall_stopped')}>{t('recall_since', { when: `${fullDay(r.at)}, ${clockTime(r.at)}` })}</Note>
			{:else}<div class="card flex flex-col items-start gap-3 p-5"><p>{t('recall_ask')}</p><Button kind="main" onclick={() => stop(r)}>{t('recall_stop')}</Button></div>{/if}

			<section class="card flex flex-col items-start gap-2 p-5" aria-labelledby="left">
				<h3 id="left" class="text-lg font-bold">{t('recall_left')}</h3>
				{#if r.left}<p><b class="text-xl">{packs(r.product, r.left)}</b><br />{t('recall_left_help', { shelf: ltr(r.product.shelf || '–') })}</p><Button href="/stock?id={r.product.id}">{t('recall_open_stock')}</Button>
				{:else}<p>{t('recall_none_left')}</p>{/if}
				{#if r.unknown}<Note tone="warn">{t('recall_unknown', { amount: packs(r.product, r.unknown) })}</Note>{/if}
			</section>

			{#if r.sources.length}
				<section class="card flex flex-col gap-2 p-5" aria-labelledby="from">
					<h3 id="from" class="text-lg font-bold">{t('recall_from')}</h3>
					<ul>{#each r.sources as s, i (i)}<li class="flex flex-wrap gap-x-4 border-t border-line py-2 first:border-t-0"><b class="min-w-0 flex-1 basis-40">{ltr(s.supplier)}{#if s.invoice}<span class="block text-sm font-normal text-muted">{t('invoice_number')}: {ltr(s.invoice)}</span>{/if}</b><span>{fullDay(s.at)}</span><span>{packs(r.product, s.qty)}</span></li>{/each}</ul>
				</section>
			{/if}

			<section class="card flex flex-col gap-3 p-5" aria-labelledby="sold">
				<div class="flex flex-wrap items-center gap-3"><h3 id="sold" class="me-auto text-lg font-bold">{t('recall_sold', { count: ltr(r.sales.length) })}</h3>{#if r.sales.length}<Button onclick={() => copy(r)}>{copied ? t('help_copied') : t('recall_copy')}</Button>{/if}</div>
				{#if r.sales.length}
					<p class="text-muted">{t('recall_sold_help')}</p>
					<ul>{#each r.sales as s (s.number)}<li class="flex flex-wrap items-center gap-x-4 border-t border-line py-2"><b class="w-28">{ltr(s.number)}</b><span class="min-w-0 flex-1 basis-40">{fullDay(s.at)}, {clockTime(s.at)}{#if s.reference}<span class="block text-sm text-muted">{t('mobile_money')}: {ltr(s.reference)}</span>{/if}</span><span>{packs(r.product, s.qty)}</span><a href="/refund?find={encodeURIComponent(s.number)}" class="inline-flex min-h-11 items-center font-semibold text-brand underline underline-offset-4" aria-label="{t('receipt')} {ltr(s.number)}">{t('receipt')}</a></li>{/each}</ul>
				{:else}<p>{t('recall_none_sold')}</p>{/if}
			</section>
			{#if r.at}<div><Button kind="quiet" onclick={() => lift(r)}>{t('recall_lift')}</Button></div>{/if}
		</div>
	{:else}
		<p class="max-w-3xl">{t('recall_help')}</p>
		<div class="flex max-w-3xl"><SearchField bind:value={code} label={t('recall_search')} oninput={find} onsubmit={() => found.length === 1 && show(found[0].product_id, found[0].code)} /></div>
		{#if found.length}
			{#if !searched}<h2>{t('recall_now')}</h2>{/if}
			<ul class="card max-w-3xl overflow-hidden" aria-label={searched ? t('batches') : t('recall_now')}>
				{#each found as m (m.product_id + m.code)}
					<li><button type="button" onclick={() => show(m.product_id, m.code)} class="flex min-h-14 w-full flex-wrap items-center gap-x-4 border-b border-line px-4 py-2 text-start hover:bg-soft"><b class="min-w-0 flex-1 basis-40">{ltr(m.name)}</b><span>{t('batch')} <b>{ltr(m.code)}</b></span><span class="text-muted">{month(m.expires)}</span>{#if m.recalled}<span class="rounded-xl bg-bad-bg px-2 py-px text-[0.8125rem] font-bold text-bad">{t('recalled')}</span>{/if}</button></li>
				{/each}
			</ul>
		{:else if searched}<Note title={t('recall_never', { batch: ltr(searched) })}>{t('recall_never_help')}</Note>{/if}
	{/if}
</Page>
