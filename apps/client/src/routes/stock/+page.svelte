<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import type { StockDetail } from '#lib/bindings/StockDetail.ts';
	import { fullName, LOOKS_LIKE_BARCODE } from '#lib/features/sell/sale.svelte.ts';
	import CorrectBatch from '#lib/features/stock/CorrectBatch.svelte';
	import ThrowAway from '#lib/features/stock/ThrowAway.svelte';
	import { sale } from '#lib/features/sell/sale.svelte.ts';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import Note from '#lib/ui/Note.svelte';
	import { packs } from '#lib/features/stock/packs.ts';
	import { onScan } from '#lib/scanner.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, dayMonth, money, month } from '#lib/shop.svelte.ts';
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import { formName, reasonName, unitLow } from '#lib/units.ts';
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
	let correcting = $state('');
	/** Products that are no longer sold. They are only in the list when somebody asks for them. */
	let retired = $state<Product[]>([]);
	let stopping = $state(false);
	let message = $state('');
	let panel = $state<HTMLElement>();

	/** "Recalled" is only there when it is needed, and then it comes first. */
	const filters = ['recalled', 'expired', 'soon', 'zero', 'low', 'recount'] as const;
	const gone = $derived(!!detail && retired.some((p) => p.id === detail!.product.id));
	const shown = $derived(filter === 'retired' ? retired : filter === 'new' ? list.filter((p) => p.unchecked) : filter === 'all' ? list : list.filter((p) => p.alert === filter));
	const options = $derived<[string, string][]>([['all', t('filter_all', { count: list.length })], ...filters.filter((f) => f !== 'recalled' || list.some((p) => p.alert === f)).map((f) => [f, t(`filter_${f}`, { count: list.filter((p) => p.alert === f).length })] as [string, string]), ...(list.some((p) => p.unchecked) ? [['new', t('filter_new', { count: list.filter((p) => p.unchecked).length })] as [string, string]] : []), ...(retired.length ? [['retired', t('filter_retired', { count: retired.length })] as [string, string]] : [])]);

	let loading: Promise<unknown> = Promise.resolve();
	const load = () => (loading = read());
	async function read() {
		list = (await attempt(() => call('stock_list', { query }))) ?? [];
		retired = (await attempt(() => call('retired', {}))) ?? [];
	}
	/** The owner looked at a price that staff typed, or at all of them. */
	async function priceRight(ids: string[]) {
		if (!(await ownerDid(t('why_product'), () => call('products_checked', { ids })))) return;
		const now = detail?.product.id;
		await load();
		if (filter === 'new' && !shown.length) filter = 'all';
		const next = shown.find((p) => p.id === now) ?? shown[0];
		if (next) await open(next, false);
	}
	async function retire(p: Product, away: boolean) {
		if (!(await ownerDid(t('why_retire'), () => call('product_retire', { id: p.id, retired: away })))) return;
		if (away) sale.lines = sale.lines.filter((l) => l.product_id !== p.id); // an open sale cannot have it any more
		message = t(away ? 'retired_done' : 'retired_back', { name: fullName(p) });
		[stopping, detail, filter, query] = [false, null, 'all', ''];
		await load();
		const next = away ? shown[0] : list.find((x) => x.id === p.id);
		if (next) await open(next, false);
	}
	async function open(p: Product, scroll = true) {
		throwing = correcting = '';
		stopping = false;
		detail = await attempt(() => call('stock_detail', { id: p.id }));
		// On a phone the details are below the list, where nobody would notice them.
		if (scroll && !matchMedia('(min-width: 760px)').matches) requestAnimationFrame(() => panel?.scrollIntoView());
	}
	/** Opens the product, whatever the list showed before. One scan after another, so that an answer never hides the next one. */
	let scans: Promise<unknown> = Promise.resolve();
	const scanned = (code: string) => (scans = scans.then(() => find(code)));
	async function find(code: string) {
		await loading; // the scanner may have typed into the search box
		const hit = await attempt(() => call('scan', { code }));
		if (!hit) return;
		[query, filter, message] = ['', 'all', ''];
		await load();
		await open(hit.product);
	}
	onMount(() => onScan(scanned));
	onMount(async () => {
		await load();
		const wanted = page.url.searchParams.get('filter');
		if (filters.some((f) => f === wanted) || (wanted === 'new' && list.some((p) => p.unchecked))) filter = wanted!;
		const first = list.find((p) => p.id === page.url.searchParams.get('id')) ?? shown[0];
		if (first) open(first, false);
	});
</script>

<Page title={t('nav_stock')} sideLabel={t('details')}>
	{#snippet tools()}<Button href="/stock/count">{t('count_stock')}</Button><Button href="/stock/product">{t('add_product')}</Button>{/snippet}
	{#if message}<Note tone="good">{message}</Note>{/if}
	{#if filter === 'new'}<Note action={t('prices_right')} onaction={() => priceRight([])}>{t('prices_new')}</Note>{/if}
	<div class="flex"><SearchField bind:value={query} label={t('stock_search')} oninput={load} onsubmit={() => (LOOKS_LIKE_BARCODE.test(query.trim()) ? scanned(query.trim()) : load())} /></div>
	<Chips label={t('show')} {options} bind:value={filter} pick={(f) => { message = ''; const p = f === 'retired' ? retired[0] : f === 'new' ? list.find((x) => x.unchecked) : list.find((x) => f === 'all' || x.alert === f); if (p) open(p, false); }} />
	<div class="card overflow-x-auto">
		<table class="rows">
			<thead><tr><th scope="col" class="w-[46%]">{t('product')}</th><th scope="col">{t('in_stock')}</th><th scope="col">{t('next_expiry')}</th><th scope="col">{t('shelf')}</th></tr></thead>
			<tbody>
				{#each shown as p (p.id)}
					<tr class={detail?.product.id === p.id ? 'bg-soft' : ''}>
						<th scope="row"><button type="button" aria-pressed={detail?.product.id === p.id} onclick={() => open(p)} class="-ms-2.5 flex min-h-11 w-full flex-wrap items-center gap-x-2 rounded-[0.625rem] px-2.5 text-start"><b>{fullName(p)}</b> {formName(p.form)} <Tag product={p} /></button></th>
						<td data-label={t('in_stock')}>{#if p.expired_stock || p.recalled_stock}<span>{t('stock_to_sell', { amount: packs(p, p.stock) })}{#if p.recalled_stock}<b class="block text-bad">{t('stock_recalled', { amount: packs(p, p.recalled_stock) })}</b>{/if}{#if p.expired_stock}<b class="block text-bad">{t('stock_expired', { amount: packs(p, p.expired_stock) })}</b>{/if}</span>{:else}{packs(p, p.stock)}{/if}</td><td data-label={t('next_expiry')}>{month(p.expires)}</td><td data-label={t('shelf')}>{ltr(p.shelf || '–')}</td>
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
				<div><h2 class="text-[1.375rem]">{fullName(p)}</h2><span class="text-muted">{[formName(p.form), `${t('shelf')} ${ltr(p.shelf || '–')}`, app.shop?.vat_rate ? t(p.vat ? 'vat_yes' : 'vat_no') : ''].filter(Boolean).join(', ')}</span></div>
				{#if p.unchecked && !gone}<div class="note flex flex-col gap-3 bg-soft"><span>{t('price_new')} {#each p.units as u (u.name)}<b class="block tabular-nums">{t('price_each', { price: money(u.price), unit: unitLow(u.name) })}</b>{/each}</span><Button onclick={() => priceRight([p.id])}>{t('price_right')}</Button></div>{/if}
				{#if gone}<div class="note bg-soft">{t('retired_note')}</div>
				{:else if p.alert}<div class="note {['expired', 'recalled'].includes(p.alert) ? 'bg-bad-bg text-bad' : 'bg-warn-bg text-warn'}">{t(`advice_${p.alert}` as Key)}</div>{/if}
				<section class="flex flex-col gap-1"><h3 class="font-bold">{t('batches')}</h3>
					{#each detail.batches as b (b.id)}<div class="flex gap-3 border-b border-line py-2"><b class="flex-1 {b.recalled ? 'text-bad' : ''}">{b.code ? ltr(b.code) : t('batch_unknown')}{#if b.recalled}<a href="/more/recall?product={p.id}&batch={encodeURIComponent(b.code)}" class="block text-sm underline underline-offset-4">{t('recalled')}</a>{/if}</b><span class="flex-1 {b.expired ? 'font-bold text-bad' : ''}">{month(b.expires)}</span><span class="flex-1 text-end">{packs(p, b.qty)}</span></div>
						{#if throwing === b.id}<ThrowAway product={p} batch={b} close={() => (throwing = '')} done={async () => { await load(); await open(p, false); }} />
						{:else if correcting === b.id}<CorrectBatch batch={b} close={() => (correcting = '')} done={async () => { await load(); await open(p, false); }} />
						{:else if b.qty > 0}<div class="flex flex-wrap justify-end gap-1"><Button kind="quiet" aria-label={t('batch_correct_title', { batch: b.code ? ltr(b.code) : t('batch_unknown') })} onclick={() => { correcting = b.id; throwing = ''; }}>{t('batch_correct')}</Button><Button kind={b.expired || b.recalled ? 'plain' : 'quiet'} class="self-end" aria-label={t('throw_batch', { batch: b.code ? ltr(b.code) : t('batch_unknown') })} onclick={() => { throwing = b.id; correcting = ''; }}>{t('throw_away')}…</Button></div>{/if}{:else}<p class="text-muted">{t('no_batches')}</p>{/each}
				</section>
				<section class="flex flex-col gap-1"><h3 class="font-bold">{t('what_changed')}</h3>
					{#each detail.movements as m, i (i)}<div class="flex gap-3 border-b border-line py-2"><span class="w-20 shrink-0 text-muted">{dayMonth(m.at)}</span><span class="flex-1">{t(`move_${m.kind}` as Key)}{m.note ? `: ${reasonName(m.note)}` : ''}</span><b class="text-end">{m.qty > 0 ? '+' : '−'}{packs(p, Math.abs(m.qty))}</b></div>{/each}
				</section>
				<div class="mt-auto flex flex-col gap-2.5">
					{#if gone}<Button kind="main" onclick={() => retire(p, false)}>{t('retired_bring_back')}</Button><p class="text-muted">{t('retired_code')}</p>
					{:else if stopping}
						<div class="note flex flex-col gap-3 bg-warn-bg"><b class="text-warn">{t('retire_title', { name: fullName(p) })}</b><p>{t('retire_help')}</p><div class="flex gap-2"><Button onclick={() => (stopping = false)}>{t('back')}</Button><Button kind="main" class="flex-1" onclick={() => retire(p, true)}>{t('retire')}</Button></div></div>
					{:else}<Button href="/stock/product?id={p.id}">{t('edit')}</Button><Button kind="quiet" onclick={() => (stopping = true)}>{t('retire')}…</Button>{/if}
				</div>
			{/if}
		</div>
	{/snippet}
</Page>
