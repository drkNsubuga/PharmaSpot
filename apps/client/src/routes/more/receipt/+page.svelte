<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { Receipt } from '#lib/bindings/Receipt.ts';
	import { printReceipt } from '#lib/features/sell/print.svelte.ts';
	import ReceiptPaper from '#lib/features/sell/ReceiptPaper.svelte';
	import { asOwner, ownerDid } from '#lib/owner.svelte.ts';
	import { small } from '#lib/picture.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app } from '#lib/shop.svelte.ts';
	import { t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import FieldError from '#lib/ui/FieldError.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let open = $state(false);
	let saved = $state(false);
	let shop = $state($state.snapshot(app.shop!));
	let logo = $state('');
	/** Base64 to save, "" to remove, null when the logo did not change. */
	let fresh = $state<string | null>(null);
	let logoWrong = $state('');
	let file = $state<HTMLInputElement>();

	onMount(async () => {
		open = await ownerDid(t('why_settings'));
		if (!open) return goto('/more');
		logo = await call('logo', {});
	});
	async function take(files: FileList | null) {
		if (!files?.length) return;
		const next = await small(files[0]);
		logoWrong = next ? '' : t('error_not_a_picture');
		if (next) [fresh, logo] = [next, `data:image/jpeg;base64,${next}`];
	}
	async function save(e: SubmitEvent) {
		e.preventDefault();
		saved = false;
		const next = $state.snapshot(shop);
		const done = await attempt(() =>
			asOwner(t('why_settings'), async () => {
				await call('save_shop', { shop: next });
				if (fresh !== null) await call('save_logo', { content: fresh });
				return true;
			})
		);
		if (!done) return;
		fresh = null;
		await app.refresh();
		saved = true;
	}
	const unit = 10 ** (app.shop?.decimals ?? 0);
	/** Invented, so nobody takes it for a real sale. */
	const rate = app.shop?.vat_rate ?? 0;
	const [soap, soapVat] = rate ? [500 * unit, Math.round((500 * unit * rate) / (10000 + rate))] : [0, 0];
	const sample = $derived<Receipt>({
		id: '', number: 'T1-000123', at: Date.now(), gross: 4000 * unit + soap, discount: 0, total: 4000 * unit + soap, change: 2000 * unit - soap, refunded: 0, vat: soapVat, refunded_vat: 0,
		paid: [
			{ method: 'cash', amount: 3000 * unit + soap, given: 5000 * unit, reference: '', returned: 0 },
			{ method: 'mobile', amount: 1000 * unit, given: 1000 * unit, reference: 'MP24817735', returned: 0 }
		],
		lines: [
			{ id: '1', name: 'Paracetamol 500 mg', unit: 'Strip', qty: 1, price: 1000 * unit, net: 0, returned: 0, vat_rate: 0, vat: 0, batches: 'P63 05/2028' },
			{ id: '2', name: 'Amoxicillin 500 mg', unit: 'Strip', qty: 1, price: 3000 * unit, net: 0, returned: 0, vat_rate: 0, vat: 0, batches: 'A204 03/2028' },
			...(rate ? [{ id: '3', name: 'Hand soap 100 g', unit: 'Piece', qty: 1, price: soap, net: 0, returned: 0, vat_rate: rate, vat: soapVat, batches: '' }] : [])
		]
	});
</script>

<Page title={t('receipt')} sideLabel={t('preview')}>
	{#if saved}<Note tone="good">{t('settings_saved')}</Note>{/if}
	{#if open}
		<form id="receipt" onsubmit={save} class="card flex max-w-3xl flex-col gap-5 p-5">
			<div class="flex flex-wrap gap-3">
				<label class="flex grow-2 basis-56 flex-col gap-1"><span class="text-sm font-semibold">{t('shop_name')}</span><input class="field" maxlength="100" bind:value={shop.name} /></label>
				<label class="flex grow basis-40 flex-col gap-1"><span class="text-sm font-semibold">{t('phone')}</span><input class="field" inputmode="tel" maxlength="60" bind:value={shop.phone} /></label>
			</div>
			<div class="flex flex-wrap gap-3">
				<label class="flex grow-2 basis-56 flex-col gap-1"><span class="text-sm font-semibold">{t('address')}</span><textarea class="field h-auto! py-2" rows="2" maxlength="300" bind:value={shop.address}></textarea></label>
				<label class="flex grow basis-40 flex-col gap-1"><span class="text-sm font-semibold">{t('tax_number')}</span><input class="field" maxlength="60" placeholder={t('tax_number_hint')} bind:value={shop.tax_number} /></label>
			</div>
			<label class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('receipt_footer')}</span><textarea class="field h-auto! py-2" rows="2" maxlength="300" bind:value={shop.footer}></textarea></label>
			<div class="flex flex-col items-start gap-1.5">
				<b>{t('logo')}</b>
				<input bind:this={file} type="file" accept="image/*" class="sr-only" tabindex="-1" aria-label={t('logo_choose')} onchange={(e) => { take(e.currentTarget.files); e.currentTarget.value = ''; }} />
				<div class="flex gap-2"><Button onclick={() => file?.click()}>{logo ? t('picture_change') : t('logo_choose')}</Button>{#if logo}<Button kind="quiet" onclick={() => { fresh = logo = ''; }}>{t('remove')}</Button>{/if}</div>
				<FieldError id="logo-wrong" text={logoWrong} />
			</div>
			<div class="flex flex-wrap gap-x-8 gap-y-5">
				<div class="flex flex-col gap-1.5"><b>{t('paper')}</b><Chips label={t('paper')} options={[['58', t('paper_58')], ['80', t('paper_80')], ['a4', t('paper_a4')]]} bind:value={shop.receipt.paper} /></div>
				<div class="flex flex-col gap-1.5"><b>{t('text_size')}</b><Chips label={t('text_size')} options={[[false, t('normal')], [true, t('large')]]} bind:value={shop.receipt.large_text} /></div>
				<div class="flex flex-col gap-1.5"><b>{t('copies')}</b><Chips label={t('copies')} options={[[1, '1'], [2, '2'], [3, '3']]} bind:value={shop.receipt.copies} /></div>
			</div>
			<div class="flex flex-wrap gap-x-8 gap-y-5">
				<div class="flex flex-col gap-1.5"><b>{t('print_when')}</b><Chips label={t('print_when')} options={[[false, t('print_asked')], [true, t('print_always')]]} bind:value={shop.receipt.automatic} /></div>
				<div class="flex flex-col gap-1.5"><b>{t('show_batches')}</b><Chips label={t('show_batches')} options={[[true, t('yes')], [false, t('no')]]} bind:value={shop.receipt.batches} /><span class="max-w-xs text-sm text-muted">{t('show_batches_help')}</span></div>
				<div class="flex flex-col gap-1.5"><b>{t('show_barcode')}</b><Chips label={t('show_barcode')} options={[[true, t('yes')], [false, t('no')]]} bind:value={shop.receipt.barcode} /><span class="max-w-xs text-sm text-muted">{t('show_barcode_help')}</span></div>
			</div>
		</form>
	{/if}
	{#snippet side()}
		<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
			<h2>{t('preview')}</h2>
			<div data-testid="preview" class="flex justify-center rounded-md border border-edge bg-white p-4"><ReceiptPaper r={sample} {shop} {logo} /></div>
			<div class="mt-auto flex flex-col gap-2.5"><Button disabled={!open} onclick={() => printReceipt(sample, { shop: $state.snapshot(shop), logo })}>{t('print_test')}</Button><Button kind="main" type="submit" form="receipt" disabled={!open || !shop.name.trim()}>{t('save')}</Button></div>
		</div>
	{/snippet}
</Page>
