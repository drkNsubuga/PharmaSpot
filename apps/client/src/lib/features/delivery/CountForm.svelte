<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { call } from '../../core.ts';
	import type { Delivery } from '../../bindings/Delivery.ts';
	import type { Product } from '../../bindings/Product.ts';
	import { keepUnfinished, unfinished } from '../../draft.ts';
	import { tidyMonth } from './expiry.ts';
	import { attempt } from '../../problem.svelte.ts';
	import { onScan } from '../../scanner.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import { formName, unitName } from '../../units.ts';
	import FieldError from '../../ui/FieldError.svelte';
	import Chips from '../../ui/Chips.svelte';
	import Note from '../../ui/Note.svelte';
	import SearchField from '../../ui/SearchField.svelte';
	import { fullName } from '../sell/sale.svelte.ts';

	type Props = { again: Delivery | null; sent: (id: string) => void };
	let { again, sent }: Props = $props();

	/** `key` never changes, so a new line does not rebuild the box somebody is typing in. */
	interface Row { key: number; product: Product; unit: number; batch: string; expires: string; qty: string; wrong?: boolean }
	const start = untrack(() => again);
	let keys = 0;
	let supplier = $state(start?.supplier ?? '');
	let invoice = $state(start?.invoice ?? '');
	let rows = $state<Row[]>(start?.lines.map((l) => ({ key: ++keys, product: l.product, unit: l.line.unit, batch: l.line.batch, expires: l.line.expires.split('-').reverse().join('/'), qty: '' })) ?? []);
	let query = $state('');
	let matches = $state<Product[]>([]);
	let search = $state<HTMLInputElement>();

	/** What somebody counted before going to another page. */
	interface Kept { supplier: string; invoice: string; rows: { id: string; size: number; batch: string; expires: string; qty: string }[] }
	const place = start ? `delivery ${start.id}` : 'delivery';
	let ready = $state(false);
	let back = $state(false);
	onMount(async () => {
		const kept = unfinished<Kept>(place);
		if (kept) {
			// Products may have changed since, so they are read again.
			const found = await Promise.all(kept.rows.map((r) => call('product', { id: r.id }).catch(() => null)));
			[supplier, invoice] = [kept.supplier, kept.invoice];
			rows = kept.rows.flatMap((r, i) => {
				const product = found[i];
				if (!product) return [];
				const unit = product.units.findIndex((u) => u.size === r.size);
				return [{ key: ++keys, product, unit: Math.max(0, unit), batch: r.batch, expires: r.expires, qty: unit < 0 ? '' : r.qty }];
			});
			back = true;
		}
		ready = true;
	});
	$effect(() => {
		if (!ready) return;
		const now: Kept = { supplier, invoice, rows: rows.map((r) => ({ id: r.product.id, size: r.product.units[r.unit].size, batch: r.batch, expires: r.expires, qty: r.qty })) };
		const empty = start ? !now.rows.some((r) => r.qty) : !supplier && !invoice && !rows.length;
		keepUnfinished(place, empty ? null : now);
	});
	function startAgain() {
		back = false;
		[supplier, invoice] = [start?.supplier ?? '', start?.invoice ?? ''];
		rows = start ? rows.map((r) => ({ ...r, qty: '' })) : [];
	}

	onMount(() => onScan((code) => attempt(() => call('scan', { code })).then((hit) => hit && add(hit.product, Object.keys(hit.product.scans).length ? hit.unit : undefined))));

	/** The biggest pack comes first: that is how goods arrive. Unless its strips and boxes have their own barcodes. */
	function add(p: Product, unit = p.units.length - 1) {
		rows.unshift({ key: ++keys, product: p, unit, batch: '', expires: '', qty: '' });
		query = '';
		matches = [];
		requestAnimationFrame(() => document.querySelector<HTMLInputElement>('[data-first] input')?.focus());
	}
	const find = async () => (matches = query.trim() ? ((await attempt(() => call('search', { query, limit: 6 }))) ?? []) : []);
	function tidy(r: Row) {
		const month = tidyMonth(r.expires);
		r.wrong = !!r.expires.trim() && !month;
		r.expires = month ?? r.expires;
	}
	const missing = $derived(rows.filter((r) => !r.batch.trim() || !r.expires.trim() || !Number(r.qty)).length);

	async function send() {
		const lines = rows.map((r) => ({ product_id: r.product.id, unit: r.unit, batch: r.batch, expires: r.expires, qty: Number(r.qty), cost: 0, size: 0, pack: '' }));
		const id = await attempt(() => call('delivery_count', { input: { id: again?.id ?? null, supplier, invoice, lines } }));
		if (!id) return;
		ready = false;
		keepUnfinished(place, null);
		sent(id);
	}
</script>

{#if back}<Note action={t('draft_new')} onaction={startAgain}>{t('draft_back')}</Note>{/if}

<div class="flex flex-wrap gap-3">
	<label class="flex grow-2 basis-48 flex-col gap-1"><span class="text-sm font-semibold">{t('supplier')}</span><input class="field" bind:value={supplier} /></label>
	<label class="flex grow basis-32 flex-col gap-1"><span class="text-sm font-semibold">{t('invoice_number')}</span><input class="field" bind:value={invoice} /></label>
</div>
<div class="relative">
	<SearchField bind:value={query} bind:input={search} label={t('receive_search')} icon="scan" oninput={find} onsubmit={() => matches.length === 1 && add(matches[0])} />
	{#if matches.length}
		<ul class="card absolute inset-x-0 top-full z-10 mt-1 overflow-hidden shadow-lg">
			{#each matches as p (p.id)}<li><button type="button" class="min-h-12 w-full border-b border-line px-4 text-start hover:bg-soft" onclick={() => add(p)}><b>{fullName(p)}</b> {formName(p.form)}</button></li>{/each}
		</ul>
	{/if}
</div>
{#if rows.length}
	<div class="card overflow-x-auto">
		<table class="rows">
			<thead><tr><th scope="col" class="w-[34%]">{t('product')}</th><th scope="col">{t('batch')}</th><th scope="col">{t('expires')}</th><th scope="col">{t('how_many')}</th></tr></thead>
			<tbody>
				{#each rows as r, i (r.key)}
					{const name = $derived(fullName(r.product))}
					<tr data-first={i === 0 ? '' : undefined}>
						<th scope="row"><b>{name}</b><br /><Button kind="quiet" class="-ms-3" aria-label={t('remove_name', { name })} onclick={() => rows.splice(i, 1)}>{t('remove')}</Button></th>
						<td data-label={t('batch')}><input class="field uppercase" aria-label={t('batch_of', { name })} bind:value={r.batch} autocomplete="off" /></td>
						<td data-label={t('expires')}><input class="field" aria-label={t('expiry_of', { name })} placeholder="06/2028" inputmode="numeric" bind:value={r.expires} oninput={() => (r.wrong = false)} onblur={() => tidy(r)} aria-invalid={r.wrong} aria-describedby="wrong-{i}" autocomplete="off" /><FieldError id="wrong-{i}" text={r.wrong ? t('error_bad_expiry', { about: ltr(r.expires) }) : ''} /></td>
						<td data-label={t('how_many')}><div class="flex flex-wrap items-center gap-2"><input class="field w-20 text-end font-bold" aria-label={t('quantity_of', { name })} inputmode="numeric" bind:value={r.qty} /><Chips label={t('unit_of', { name })} options={r.product.units.map((u, k) => [k, unitName(u.name)])} bind:value={r.unit} /></div></td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
{:else}
	<p class="card px-5 py-10 text-center"><b>{t('receive_empty')}</b><br />{t('receive_empty_help')}</p>
{/if}
<div class="mt-auto flex flex-col gap-2 md:flex-row md:items-center md:justify-end">
	<span class="text-muted">{missing ? t('lines_missing', { count: missing }) : rows.length ? t('no_pin_needed') : ''}</span>
	<Button kind="main" disabled={!rows.length || missing > 0 || rows.some((r) => r.wrong) || !supplier.trim()} onclick={send}>{t('send_approval')}</Button>
</div>
