<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import { keepUnfinished, unfinished } from '#lib/draft.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { onScan } from '#lib/scanner.ts';
	import { amount, app, money, parseMoney } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import type { Product } from '#lib/bindings/Product.ts';
	import { picture, small, wantPicture } from '#lib/picture.svelte.ts';
	import { sale } from '#lib/features/sell/sale.svelte.ts';
	import { fullName } from '#lib/features/sell/sale.svelte.ts';
	import { scanUnit, unitLow, unitName } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import FieldError from '#lib/ui/FieldError.svelte';
	import MoneyField from '#lib/ui/MoneyField.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	const id = page.url.searchParams.get('id');
	/** Form → [base unit, does it come in strips?] */
	const FORMS: Record<string, [string, boolean]> = { tablet: ['Tablet', true], capsule: ['Capsule', true], syrup: ['Bottle', false], cream: ['Tube', false], injection: ['Vial', false], inhaler: ['Inhaler', false], sachet: ['Sachet', false], other: ['Piece', false] };
	const blank = () => ({ name: '', strength: '', brand: '', form: 'tablet', shelf: '', low: '', zero: 'warn', codes: [{ code: page.url.searchParams.get('code') ?? '', pack: '' }], price: '', strip: '10', stripPrice: '', box: '', boxPrice: '', vat: false });
	/** A new product somebody was typing. A scanned barcode that is not the same one starts a new form. */
	const kept = id ? null : unfinished<{ f: ReturnType<typeof blank>; fresh: string | null }>('product');
	const asked = blank().codes[0].code;
	const back = kept && (!asked || kept.f.codes?.some((c) => c.code === asked)) ? kept : null;
	let f = $state({ ...blank(), ...back?.f });
	let again = $state(!!back);
	let saved = $state('');
	/** What is saved, and the new picture: base64, "" to remove, null to keep. */
	let old = $state<Product | null>(null);
	let fresh = $state<string | null>(back?.fresh ?? null);
	$effect(() => {
		if (id) return;
		const now = { f: $state.snapshot(f), fresh };
		const typed = f.name || f.price || f.stripPrice || f.boxPrice || f.strength || f.brand || f.codes.length > 1 || fresh;
		keepUnfinished('product', typed ? now : null);
	});
	let pictureWrong = $state('');
	let file = $state<HTMLInputElement>();
	let over = $state(false);
	const shownPicture = $derived(fresh ? `data:image/jpeg;base64,${fresh}` : fresh === null && old ? picture(old) : undefined);
	$effect(() => {
		if (old) wantPicture(old);
	});
	async function take(files: FileList | null | undefined) {
		if (!files?.length) return;
		const next = await small(files[0]);
		pictureWrong = next ? '' : t('error_not_a_picture');
		if (next) fresh = next;
	}

	onMount(() => {
		if (id)
			attempt(() => call('product', { id })).then((p) => {
				if (!p) return;
				old = p;
				const [strip, box] = ['Strip', 'Box'].map((n) => p.units.find((u, i) => i > 0 && u.name === n));
				f = { name: p.name, strength: p.strength, brand: p.brand, form: p.form, shelf: p.shelf, low: String(p.low / (p.units[1]?.name === 'Strip' ? p.units[1].size : 1)), zero: p.zero_rule, codes: p.barcodes.length ? p.barcodes.map((code) => ({ code, pack: p.units.find((u) => u.size === p.scans[code])?.name ?? '' })) : blank().codes, price: amount(p.units[0].price), strip: String(strip?.size ?? ''), stripPrice: strip ? amount(strip.price) : '', box: String(box?.size ?? ''), boxPrice: box ? amount(box.price) : '', vat: p.vat };
			});
		return onScan(scanned);
	});

	const [usualBase, strips] = $derived(FORMS[f.form] ?? FORMS.other);
	/** Somebody may have named the pack, such as "Tube 15 g". That name stays as long as the form does. */
	const base = $derived(old && old.form === f.form ? old.units[0].name : usualBase);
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
		return p && Number(size) ? t('price_each', { price: money(Math.round(p / Number(size))), unit: unitLow(base) }) : '';
	};

	/** Most products have one barcode, so there is one box. The list opens when there is more to say. */
	let several = $state(false);
	const codeList = $derived(several || f.codes.length > 1 || f.codes.some((c) => c.pack));
	let codeWrong = $state('');
	const scanPack = $derived(units[scanUnit(units)].name);
	/** `pack` is empty for the usual one, so it follows when strips are added later. */
	const packOf = (c: { pack: string }) => (units.some((u) => u.name === c.pack) ? c.pack : scanPack);
	/** The name of another product that has this barcode. The core refuses it too, but only when saving. */
	async function takenBy(code: string) {
		const hit = await call('scan', { code }).catch(() => null);
		return hit && hit.product.id !== id ? fullName(hit.product) : '';
	}
	async function check(code: string) {
		const other = code.trim() && (await takenBy(code));
		codeWrong = other ? t('error_barcode_used', { about: other }) : '';
	}
	async function scanned(code: string) {
		await check(code);
		if (codeWrong) return;
		if (f.codes.some((c) => c.code.trim() === code)) return void (codeWrong = t('barcode_twice'));
		const empty = f.codes.find((c) => !c.code.trim());
		if (empty) empty.code = code;
		else f.codes.push({ code, pack: '' });
	}
	function anotherCode() {
		several = true;
		if (f.codes.at(-1)?.code.trim()) f.codes.push({ code: '', pack: '' });
		requestAnimationFrame(() => [...document.querySelectorAll<HTMLInputElement>('[data-codes] input')].at(-1)?.focus());
	}
	function dropCode(i: number) {
		f.codes.splice(i, 1);
		if (!f.codes.length) f.codes.push({ code: '', pack: '' });
		codeWrong = '';
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		const codes = f.codes.map((c) => ({ code: c.code.trim(), size: units.find((u) => u.name === c.pack)?.size })).filter((c) => c.code);
		const input = { id, name: f.name, strength: f.strength, form: f.form, brand: f.brand, shelf: f.shelf, low: Math.round(Number(f.low || 0) * (usual.name === 'Strip' ? usual.size : 1)), zero_rule: f.zero, units, barcodes: codes.map((c) => c.code), scans: Object.fromEntries(codes.flatMap((c) => (c.size ? [[c.code, c.size]] : []))), picture: fresh, vat: app.shop?.vat_rate ? !!f.vat : null };
		const p = await attempt(() => asOwner(t(id ? 'why_product' : 'why_vat'), () => call('save_product', { input })));
		if (!p) return;
		if (id) return goto(`/stock?id=${id}`);
		keepUnfinished('product', null);
		if (page.url.searchParams.has('sale')) {
			await sale.add(p); // the customer is still waiting
			return goto('/');
		}
		saved = `${p.name} ${p.strength}`;
		f = { ...blank(), form: f.form, strip: f.strip, codes: [{ code: '', pack: '' }] };
		several = false;
		fresh = null;
	}
</script>

{#snippet text(label: string, key: 'name' | 'strength' | 'brand' | 'shelf' | 'low', size: string, mode?: 'numeric')}
	<label class="flex min-w-0 flex-col gap-1 {size}"><span class="text-sm font-semibold">{label}</span><input class="field" bind:value={f[key]} inputmode={mode} autocomplete="off" /></label>
{/snippet}

<svelte:window onpaste={(e) => take(e.clipboardData?.files)} />

<Page title={id ? t('edit_product') : t('add_product')} sideLabel={t('preview')}>
	{#if again && !saved}<Note action={t('draft_new')} onaction={() => { again = false; f = blank(); fresh = null; }}>{t('draft_back')}</Note>{/if}
	{#if saved}<Note tone="good" title={t('product_saved', { name: ltr(saved) })} action={t('nav_receive')} onaction={() => goto('/receive')}>{t('product_saved_help')}</Note>{/if}
	<form id="product" onsubmit={save} class="flex flex-col gap-4.5">
		<div class="flex flex-wrap gap-3">{@render text(t('medicine_name'), 'name', 'grow-3 basis-56')}{@render text(t('strength'), 'strength', 'grow basis-28')}{@render text(t('brand_optional'), 'brand', 'grow-2 basis-40')}</div>
		<div class="flex flex-col gap-1.5"><span class="text-sm font-semibold">{t('form')}</span><Chips label={t('form')} options={Object.keys(FORMS).map((k) => [k, t(`form_${k as 'tablet'}`)])} bind:value={f.form} /></div>
		<div class="flex flex-wrap gap-3">{#if !codeList}<div class="flex min-w-0 grow-2 basis-48 flex-col"><label class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('barcode_optional')}</span><input class="field" bind:value={f.codes[0].code} onchange={() => check(f.codes[0].code)} aria-describedby="code-wrong" autocomplete="off" /></label><FieldError id="code-wrong" text={codeWrong} />{#if f.codes[0].code.trim()}<Button kind="quiet" class="-ms-3 self-start" onclick={anotherCode}>{t('barcode_more')}</Button>{/if}</div>{/if}{@render text(t('shelf'), 'shelf', 'grow basis-24')}{@render text(t('warn_below', { unit: unitLow(usual.name) }), 'low', 'grow basis-40', 'numeric')}</div>
		{#if codeList}
			<section data-codes class="card flex flex-col gap-3 p-4" aria-labelledby="barcodes">
				<div><h2 id="barcodes">{t('barcodes')}</h2><p class="text-muted">{t('barcodes_help')}{units.length > 1 ? ` ${t('barcode_pack_help')}` : ''}</p></div>
				{#each f.codes as c, i (c)}
					<div class="flex flex-wrap items-center gap-x-3 gap-y-2">
						<input class="field w-auto! grow basis-40" aria-label={t('barcode_row', { number: i + 1 })} bind:value={c.code} onchange={() => check(c.code)} aria-describedby="code-wrong" autocomplete="off" />
						{#if units.length > 1}<Chips label={t('barcode_sells', { number: i + 1 })} options={units.map((u) => [u.name, unitName(u.name)])} value={packOf(c)} pick={(name) => (c.pack = name === scanPack ? '' : name)} />{/if}
						<Button kind="quiet" aria-label={t('barcode_remove', { number: i + 1 })} onclick={() => dropCode(i)}>{t('remove')}</Button>
					</div>
				{/each}
				<FieldError id="code-wrong" text={codeWrong} />
				<Button class="self-start" onclick={anotherCode}>{t('barcode_add')}</Button>
			</section>
		{/if}
		<div class="card overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col">{t('sell_by')}</th><th scope="col">{t('contains')}</th><th scope="col">{t('price')}</th></tr></thead>
				<tbody>
					<tr><th scope="row"><b>{unitName(base)}</b></th><td data-label={t('contains')}>1</td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: unitName(base) })} bind:value={f.price} /></td></tr>
					{#if strips}<tr><th scope="row"><b>{t('unit_strip')}</b></th><td data-label={t('contains')}><input class="field w-24 text-end" aria-label={t('units_in', { unit: t('unit_strip') })} inputmode="numeric" bind:value={f.strip} /></td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: t('unit_strip') })} bind:value={f.stripPrice} /><span class="block text-end text-sm text-muted">{each(f.stripPrice, f.strip)}</span></td></tr>{/if}
					<tr><th scope="row"><b>{t('unit_box')}</b><span class="block text-sm text-muted">{t('optional')}</span></th><td data-label={t('contains')}><input class="field w-24 text-end" aria-label={t('units_in', { unit: t('unit_box') })} inputmode="numeric" bind:value={f.box} aria-invalid={!!boxWrong} aria-describedby="box-wrong" /><FieldError id="box-wrong" text={boxWrong} /></td><td data-label={t('price')}><MoneyField label={t('price_of', { unit: t('unit_box') })} bind:value={f.boxPrice} /><span class="block text-end text-sm text-muted">{each(f.boxPrice, f.box)}</span></td></tr>
				</tbody>
			</table>
		</div>
		<div class="flex flex-col gap-2"><b>{t('zero_rule')}</b><Chips label={t('zero_rule')} options={[['warn', t('zero_warn')], ['block', t('zero_block')]]} bind:value={f.zero} /><span class="text-muted">{f.zero === 'warn' ? t('zero_warn_help') : t('zero_block_help')}</span></div>
		{#if app.shop?.vat_rate}<div class="flex flex-col gap-2"><b>{t('vat')}</b><Chips label={t('vat')} options={[[false, t('vat_no')], [true, t('vat_yes')]]} bind:value={f.vat} /></div>{/if}
	</form>
	{#snippet side()}
		<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
			<h2>{t('shelf_label')}</h2>
			<div class="flex flex-col items-center gap-2 rounded-md border border-edge bg-white px-4 py-5 text-center text-[#14202e]"><b>{f.name ? ltr(`${f.name} ${f.strength}`) : t('medicine_name')}</b><span class="tracking-widest text-[#4b5a6d]">{ltr(f.codes[0].code || '–')}</span><strong class="text-2xl">{money(usual.price)}</strong><span class="text-[#4b5a6d]">{t('per', { unit: unitLow(usual.name) })}</span></div>
			<div class="flex flex-col gap-2">
				<h2>{t('picture_optional')}</h2>
				<input bind:this={file} type="file" accept="image/*" class="sr-only" tabindex="-1" aria-label={t('picture_choose')} onchange={(e) => { take(e.currentTarget.files); e.currentTarget.value = ''; }} />
				<!-- Dropping is an extra: the button does the same. -->
				<div role="group" aria-label={t('picture_optional')} ondragover={(e) => { e.preventDefault(); over = true; }} ondragleave={() => (over = false)} ondrop={(e) => { e.preventDefault(); over = false; take(e.dataTransfer?.files); }} class="flex flex-col items-center gap-3 rounded-xl border-[1.5px] border-dashed p-4 text-center {over ? 'border-brand bg-soft' : 'border-edge'}">
					{#if shownPicture}<img src={shownPicture} alt={t('picture_of', { name: f.name || t('medicine_name') })} class="max-h-32 max-w-full rounded-lg bg-white object-contain" />{:else}<p class="text-muted">{t('picture_help')}</p>{/if}
					<div class="flex flex-wrap justify-center gap-2"><Button onclick={() => file?.click()}>{shownPicture ? t('picture_change') : t('picture_choose')}</Button>{#if shownPicture}<Button kind="quiet" onclick={() => (fresh = '')}>{t('remove')}</Button>{/if}</div>
				</div>
				<FieldError id="picture-wrong" text={pictureWrong} />
			</div>
			<div class="mt-auto"><Button kind="main" type="submit" form="product" disabled={!f.name.trim() || !f.price || !!boxWrong} class="w-full">{t('save_product')}</Button></div>
		</div>
	{/snippet}
</Page>
