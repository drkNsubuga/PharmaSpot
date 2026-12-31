<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import { asOwner, ownerDid } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { amount, app, parseMoney, parseRate } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Currency from '#lib/features/shop/Currency.svelte';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import FieldError from '#lib/ui/FieldError.svelte';
	import MoneyField from '#lib/ui/MoneyField.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import RecoveryCode from '#lib/ui/RecoveryCode.svelte';

	let open = $state(false);
	let shop = $state({ ...app.shop! });
	let float = $state(amount(app.shop!.float_amount));
	let taxed = $state(!!app.shop!.vat_rate);
	let rate = $state(app.shop!.vat_rate ? String(app.shop!.vat_rate / 100) : '');
	const rateWrong = $derived(taxed && !!rate && parseRate(rate) === null);
	/** VAT was just turned on, so the products are next. */
	let choosing = $state(false);
	let pin = $state('');
	let saved = $state('');
	onMount(async () => {
		open = await ownerDid(t('why_settings'));
		if (!open) goto('/more');
	});
	async function save(e: SubmitEvent) {
		e.preventDefault();
		const next = { ...$state.snapshot(shop), float_amount: parseMoney(float) ?? 0, vat_rate: taxed ? (parseRate(rate) ?? 0) : 0 };
		const before = app.shop!.vat_rate;
		if (await attempt(() => asOwner(t('why_settings'), () => call('save_shop', { shop: next })))) {
			await app.refresh();
			float = amount(app.shop!.float_amount);
			saved = t('settings_saved');
			choosing = !before && !!app.shop!.vat_rate;
		}
	}
	let code = $state('');
	async function newCode() {
		saved = '';
		code = (await attempt(() => asOwner(t('why_settings'), () => call('owner_new_code', {})))) ?? '';
	}
	async function changePin() {
		if (await ownerDid(t('why_settings'), () => call('owner_change_pin', { pin }))) [pin, saved] = ['', t('pin_changed')];
	}
</script>

<Page title={t('settings')}>
	{#if saved}<Note tone="good">{saved}</Note>{/if}
	{#if open && choosing}<Note title={t('vat_on')} action={t('vat_choose')} onaction={() => goto('/more/vat')}>{t('vat_on_help')}</Note>{/if}
	{#if open && app.shop?.vat_rate && !app.shop.tax_number.trim()}<Note tone="warn" action={t('receipt')} onaction={() => goto('/more/receipt')}>{t('vat_no_number')}</Note>{/if}
	{#if open}
		<form onsubmit={save} class="card flex max-w-3xl flex-col gap-5 p-5">
			<div class="flex flex-wrap gap-3">
				<label class="flex grow-2 basis-56 flex-col gap-1"><span class="text-sm font-semibold">{t('shop_name')}</span><input class="field" bind:value={shop.name} /></label>
			</div>
			<div class="flex flex-col gap-1.5"><Currency bind:country={shop.country} bind:currency={shop.currency} bind:decimals={shop.decimals} bind:zone={shop.time_zone} /><p class="text-muted">{t('currency_help')}</p></div>
			<p><b>{t('receipt')}:</b> <a href="/more/receipt" class="inline-flex min-h-11 items-center font-semibold text-brand underline">{t('receipt_card_help')}</a></p>
			<div class="flex flex-col gap-2"><b>{t('discount_limit')}</b><Chips label={t('discount_limit')} options={[[0, t('none')], [5, ltr('5%')], [10, ltr('10%')], [15, ltr('15%')]]} bind:value={shop.discount_limit} /></div>
			<label class="flex w-56 flex-col gap-1"><span class="text-sm font-semibold">{t('float_amount')}</span><MoneyField bind:value={float} /></label>
			<div class="flex flex-col items-start gap-2">
				<b>{t('vat')}</b><Chips label={t('vat')} options={[[false, t('vat_inactive')], [true, t('vat_active')]]} bind:value={taxed} />
				{#if taxed}
					<label class="flex w-56 flex-col gap-1"><span class="text-sm font-semibold">{t('vat_rate')}</span><span class="field-box {rateWrong ? 'border-2! border-bad!' : ''}"><input bind:value={rate} inputmode="decimal" autocomplete="off" aria-invalid={rateWrong} aria-describedby="rate-wrong rate-help" class="font-bold tabular-nums" /><span class="text-muted">%</span></span></label>
					<FieldError id="rate-wrong" text={rateWrong ? t('error_vat_rate_wrong') : ''} />
					<p id="rate-help" class="text-muted">{t('vat_rate_help')}</p>
					{#if app.shop?.vat_rate}<a href="/more/vat" class="inline-flex min-h-11 items-center font-semibold text-brand underline">{t('vat_products')}</a>{/if}
				{:else}<p class="text-muted">{t('vat_off_help')}</p>{/if}
			</div>
			<Button kind="main" type="submit" class="self-start" disabled={!shop.name.trim() || !shop.currency.trim() || parseMoney(float) === null || (taxed && parseRate(rate) === null)}>{t('save')}</Button>
		</form>
		<form onsubmit={(e) => { e.preventDefault(); changePin(); }} class="card flex max-w-3xl flex-wrap items-end gap-3 p-5">
			<label class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('pin_new')}</span><input class="field w-44 text-center text-xl tracking-[0.35em]" type="password" inputmode="numeric" maxlength="4" autocomplete="new-password" bind:value={pin} /></label>
			<Button type="submit" disabled={pin.length < 4}>{t('pin_change')}</Button>
		</form>
		<section class="card flex max-w-3xl flex-col items-start gap-4 p-5" aria-labelledby="code">
			<div><h2 id="code">{t('recovery_code')}</h2><p class="text-muted">{t('recovery_make_help')}</p></div>
			{#if code}<RecoveryCode {code} done={() => { code = ''; saved = t('recovery_safe'); }} />{:else}<Button onclick={newCode}>{t('recovery_make')}</Button>{/if}
		</section>
	{/if}
</Page>
