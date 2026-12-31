<script lang="ts">
	import { amount, app, money, parseMoney } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import { unitName } from '../../units.ts';
	import MoneyField from '../../ui/MoneyField.svelte';
	import Stepper from '../../ui/Stepper.svelte';
	import { fullName, type Sale } from './sale.svelte.ts';
	import HeldSales from './HeldSales.svelte';
	import Payment from './Payment.svelte';
	let { sale }: { sale: Sale } = $props();

	let discounting = $state(false);
	let off = $state('');
	const q = $derived(sale.quote);
	const offMoney = $derived(parseMoney(off));
	const choose = async (percent: number, money: number) => {
		if (await sale.discount(percent, money)) discounting = false;
	};
	const percents: [number, string][] = [[0, t('none')], [5, ltr('5%')], [10, ltr('10%')], [15, ltr('15%')], [20, ltr('20%')]];
</script>

<div class="flex items-center justify-between gap-3 px-5 pt-3.5 pb-2">
	<h2 class="text-xl">{t('current_sale')}</h2>
	{#if sale.lines.length || !app.held}
		<Button disabled={!sale.lines.length} onclick={() => sale.hold()}>{t('hold')}</Button>
	{:else}
		<Button onclick={() => sale.resume()}>{t('resume', { count: app.held })}</Button>
	{/if}
</div>

<div class="min-h-24 flex-1 overflow-auto px-5">
	{#if sale.choosing}
		<HeldSales {sale} list={sale.choosing} />
	{:else if discounting && sale.mode === 'cart'}
		<div class="flex flex-col gap-3.5 pb-4">
			<div class="flex items-center justify-between"><h3 class="text-lg font-bold">{t('discount')}</h3><Button kind="quiet" onclick={() => (discounting = false)}>{t('close')}</Button></div>
			<Chips label={t('discount')} options={percents} value={sale.amount ? null : sale.percent} pick={(p) => choose(p, 0)} fill />
			<form class="flex items-end gap-2" onsubmit={(e) => { e.preventDefault(); if (offMoney) choose(0, offMoney); }}>
				<label class="flex min-w-0 flex-1 flex-col gap-1"><span class="text-sm font-semibold">{t('or_amount')}</span><MoneyField bind:value={off} /></label>
				<Button type="submit" disabled={!offMoney || offMoney > (q?.gross ?? 0)}>{t('use')}</Button>
			</form>
			<p class="note bg-soft">{t('discount_help', { limit: app.shop?.discount_limit ?? 0 })}</p>
		</div>
	{:else}
		{#each q?.lines ?? [] as l (l.key)}
			<!-- The newest numbers, not the last answer: two quick taps on + must count twice. -->
			{const line = $derived(sale.lines.find((x) => x.key === l.key) ?? l)}
			{const name = $derived(fullName(l.product))}
			<div class="flex flex-col gap-1.5 border-b border-line py-2.5">
				<div class="flex justify-between gap-3"><b>{name}</b><b class="shrink-0 tabular-nums">{money(l.sum)}</b></div>
				<div class="flex items-center gap-2">
					<div class="min-w-0 flex-1"><Chips label={t('unit_of', { name })} options={l.product.units.map((u, k) => [k, unitName(u.name)])} value={line.unit} pick={(u) => sale.setUnit(l.key, u)} fill /></div>
					<Stepper value={line.qty} {name} change={(n) => (n < 1 ? sale.remove(l.key, name) : sale.setQty(l.key, n))} />
				</div>
			</div>
		{:else}
			<p class="px-6 py-16 text-center"><b>{t('ready_next')}</b><br /><span class="text-muted">{t('ready_next_help')}</span></p>
		{/each}
		{#if q && sale.mode === 'cart'}<div class="flex justify-end py-1.5"><Button kind="quiet" onclick={() => sale.empty()}>{t('sale_empty')}</Button></div>{/if}
	{/if}
</div>

<div class="flex flex-col gap-3 border-t border-line px-5 pt-3 pb-5">
	{#if sale.mode === 'cart'}
		<Button disabled={!q} onclick={() => { discounting = !discounting; off = sale.amount ? amount(sale.amount) : ''; }}>{q?.discount ? t('discount_change') : t('discount')}</Button>
	{/if}
	{#if q?.discount}
		<div class="flex justify-between tabular-nums"><span class="text-muted">{t('discount')} {sale.percent ? ltr(`${sale.percent}%`) : ''}</span><span>{money(-q.discount)}</span></div>
	{/if}
	<div class="flex items-baseline justify-between gap-3"><span class="text-muted">{sale.mode === 'pay' ? t('amount_due') : t('total')}</span><strong data-testid="total" class="text-[2rem] leading-tight tracking-tight tabular-nums">{money(q?.total ?? 0)}</strong></div>
	{#if sale.mode === 'pay' && q}
		<Payment {sale} total={q.total} />
	{:else}
		<Button kind="main" disabled={!q} onclick={() => { discounting = false; sale.startPay(); }} aria-keyshortcuts="F9">{t('take_payment')} <kbd aria-hidden="true">F9</kbd></Button>
	{/if}
</div>
