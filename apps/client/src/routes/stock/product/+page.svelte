<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { onScan } from '#lib/scanner.ts';
	import { amount, money, parseMoney } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import { sale } from '#lib/features/sell/sale.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import FieldError from '#lib/ui/FieldError.svelte';
	import MoneyField from '#lib/ui/MoneyField.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	const id = page.url.searchParams.get('id');
	/** Form → [base unit, does it come in strips?] */
	const FORMS: Record<string, [string, boolean]> = { tablet: ['Tablet', true], capsule: ['Capsule', true], syrup: ['Bottle', false], cream: ['Tube', false], injection: ['Vial', false], inhaler: ['Inhaler', false], sachet: ['Sachet', false], other: ['Piece', false] };
	const blank = () => ({ name: '', strength: '', brand: '', form: 'tablet', shelf: '', low: '', zero: 'warn', code: page.url.searchParams.get('code') ?? '', price: '', strip: '10', stripPrice: '', box: '', boxPrice: '' });
	let f = $state(blank());
	let saved = $state('');

	onMount(() => {
		if (id)
			attempt(() => call('product', { id })).then((p) => {
				if (!p) return;
				const [, strip, box] = p.units;
				f = { name: p.name, strength: p.strength, brand: p.brand, form: p.form, shelf: p.shelf, low: String(p.low / (strip?.size ?? 1)), zero: p.zero_rule, code: p.barcodes[0] ?? '', price: amount(p.units[0].price), strip: String(strip?.size ?? ''), stripPrice: strip ? amount(strip.price) : '', box: String(box?.size ?? ''), boxPrice: box ? amount(box.price) : '' };
			});
		return onScan((code) => (f.code = code));
	});

	const [base, strips] = $derived(FORMS[f.form] ?? FORMS.other);
	const units = $derived([
		{ name: base, size: 1, price: parseMoney(f.price) ?? 0 },
		...(strips && f.stripPrice ? [{ name: 'Strip', size: Number(f.strip), price: parseMoney(f.stripPrice) ?? 0 }] : []),
		...(f.boxPrice ? [{ name: 'Box', size: Number(f.box), price: parseMoney(f.boxPrice) ?? 0 }] : [])
	]);
	/** Said right at the box, before anybody tries to save. */
	const boxWrong = $derived(f.box && f.boxPrice && Number(f.box) <= (units.length > 2 ? units[1].size : 1) ? t('box_too_small') : '');
	const usual = $derived(units[Math.min(1, units.length - 1)]);
	const each = (price: string, size: string) => {
		const p = parseMoney(price);
		return p && Number(size) ? t('price_each', { price: money(Math.round(p / Number(size))), unit: base.toLowerCase() }) : '';
	};

	async function save(e: SubmitEvent) {
		e.preventDefault();
		const input = { id, name: f.name, strength: f.strength, form: f.form, brand: f.brand, shelf: f.shelf, low: Math.round(Number(f.low || 0) * (usual.name === 'Strip' ? usual.size : 1)), zero_rule: f.zero, units, barcodes: f.code ? [f.code] : [] };
		const p = await attempt(() => asOwner(t('why_product'), () => call('save_product', { input })));
		if (!p) return;
		if (id) return goto(`/stock?id=${id}`);
		if (page.url.searchParams.has('sale')) {
			await sale.add(p); // the customer is still waiting
			return goto('/');
		}
		saved = `${p.name} ${p.strength}`;
		f = { ...blank(), form: f.form, strip: f.strip, code: '' };
	}
</script>

{#snippet text(label: string, key: 'name' | 'strength' | 'brand' | 'shelf' | 'code' | 'low', size: string, mode?: 'numeric')}
	<label class="flex min-w-0 flex-col gap-1 {size}"><span class="text-sm font-semibold">{label}</span><input class="field" bind:value={f[key]} inputmode={mode} autocomplete="off" /></label>
{/snippet}

<Page title={id ? t('edit_product') : t('add_product')} sideLabel={t('preview')}>
	{#if saved}<Note tone="good" title={t('product_saved', { name: ltr(saved) })} action={t('nav_receive')} onaction={() => goto('/receive')}>{t('product_saved_help')}</Note>{/if}
	<form id="product" onsubmit={save} class="flex flex-col gap-4.5">
		<div class="flex flex-wrap gap-3">{@render text(t('medicine_name'), 'name', 'grow-3 basis-56')}{@render text(t('strength'), 'strength', 'grow basis-28')}{@render text(t('brand_optional'), 'brand', 'grow-2 basis-40')}</div>
		<div class="flex flex-col gap-1.5"><span class="text-sm font-semibold">{t('form')}</span><Chips label={t('form')} options={Object.keys(FORMS).map((k) => [k, t(`form_${k as 'tablet'}`)])} bind:value={f.form} /></div>
		<div class="flex flex-wrap gap-3">{@render text(t('barcode_optional'), 'code', 'grow-2 basis-48')}{@render text(t('shelf'), 'shelf', 'grow basis-24')}{@render text(t('warn_below', { unit: usual.name.toLowerCase() }), 'low', 'grow basis-40', 'numeric')}</div>
		<div class="card overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col">{t('sell_by')}</th><th scope="col">{t('contains')}</th><th scope="col">{t('price')}</th></tr></thead>
				<tbody>
					<tr><th scope="row"><b>{base}</b></th><td data-label={t('contains')}>1</td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: base })} bind:value={f.price} /></td></tr>
					{#if strips}<tr><th scope="row"><b>{t('strip')}</b></th><td data-label={t('contains')}><input class="field w-24 text-end" aria-label={t('units_in', { unit: t('strip') })} inputmode="numeric" bind:value={f.strip} /></td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: t('strip') })} bind:value={f.stripPrice} /><span class="block text-end text-sm text-muted">{each(f.stripPrice, f.strip)}</span></td></tr>{/if}
					<tr><th scope="row"><b>{t('box')}</b><span class="block text-sm text-muted">{t('optional')}</span></th><td data-label={t('contains')}><input class="field w-24 text-end" aria-label={t('units_in', { unit: t('box') })} inputmode="numeric" bind:value={f.box} aria-invalid={!!boxWrong} aria-describedby="box-wrong" /><FieldError id="box-wrong" text={boxWrong} /></td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: t('box') })} bind:value={f.boxPrice} /><span class="block text-end text-sm text-muted">{each(f.boxPrice, f.box)}</span></td></tr>
				</tbody>
			</table>
		</div>
		<div class="flex flex-col gap-2"><b>{t('zero_rule')}</b><Chips label={t('zero_rule')} options={[['warn', t('zero_warn')], ['block', t('zero_block')]]} bind:value={f.zero} /><span class="text-muted">{f.zero === 'warn' ? t('zero_warn_help') : t('zero_block_help')}</span></div>
	</form>
	{#snippet side()}
		<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
			<h2>{t('shelf_label')}</h2>
			<div class="flex flex-col items-center gap-2 rounded-md border border-edge bg-white px-4 py-5 text-center text-[#14202e]"><b>{f.name ? ltr(`${f.name} ${f.strength}`) : t('medicine_name')}</b><span class="tracking-widest text-[#4b5a6d]">{ltr(f.code || '–')}</span><strong class="text-2xl">{money(usual.price)}</strong><span class="text-[#4b5a6d]">{t('per', { unit: usual.name.toLowerCase() })}</span></div>
			<div class="mt-auto"><Button kind="main" type="submit" form="product" disabled={!f.name.trim() || !f.price || !!boxWrong} class="w-full">{t('save_product')}</Button></div>
		</div>
	{/snippet}
</Page>
