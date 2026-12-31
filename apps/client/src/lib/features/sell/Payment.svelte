<script lang="ts">
	import { untrack } from 'svelte';
	import { amount, money, parseMoney } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import type { Sale } from './sale.svelte.ts';
	let { sale, total }: { sale: Sale; total: number } = $props();

	let method = $state<'cash' | 'mobile' | 'card'>('cash');
	let given = $state(untrack(() => sale.early ?? ''));
	let reference = $state('');
	let busy = $state(false);
	let input = $state<HTMLInputElement>();
	$effect(() => {
		input?.focus();
		sale.early = null;
	});

	const cash = $derived(parseMoney(given) ?? 0);
	const short = $derived(given !== '' && cash < total);
	const off = $derived(busy || (method === 'cash' ? cash < total : method === 'mobile' && reference.trim().length < 6));

	/** The exact amount, then the round amounts people usually hand over. */
	const quick = $derived.by(() => {
		const size = 10 ** (Math.max(1, String(total).length) - 1);
		return [...new Set([total, ...[1, 5, 10].map((n) => Math.ceil(total / (n * size)) * n * size)])].slice(0, 4);
	});

	async function finish(e: SubmitEvent) {
		e.preventDefault();
		if (off) return;
		busy = true;
		await sale.finish(method, method === 'cash' ? cash : 0, method === 'mobile' ? reference : '');
		busy = false;
	}
</script>

<form class="flex flex-col gap-3" onsubmit={finish}>
	<Chips label={t('how_paid')} options={[['cash', t('cash')], ['mobile', t('mobile_money')], ['card', t('card')]]} bind:value={method} fill />
	{#if method === 'cash'}
		<div class="flex gap-2">
			{#each quick as n (n)}
				<button type="button" onclick={() => { given = amount(n); input?.focus(); }} class="min-h-11 min-w-0 flex-1 rounded-xl border-[1.5px] border-edge px-1 font-bold tabular-nums">{n === total ? t('exact') : ltr(amount(n))}</button>
			{/each}
		</div>
		<label class="flex items-center gap-3"><span class="shrink-0">{t('cash_received')}</span><input bind:this={input} bind:value={given} inputmode="decimal" autocomplete="off" class="field h-12 bg-bg text-end text-xl font-bold tabular-nums" /></label>
		<div class="flex items-baseline justify-between"><span>{short ? t('still_to_pay') : t('change')}</span><strong data-testid="change" class="text-2xl tabular-nums">{money(short ? total - cash : Math.max(0, cash - total))}</strong></div>
	{:else if method === 'mobile'}
		<p class="note bg-warn-bg text-warn"><b>{t('mobile_check_title')}</b> {t('mobile_check')}</p>
		<label class="flex items-center gap-3"><span class="shrink-0">{t('transaction_id')}</span><input bind:this={input} bind:value={reference} autocomplete="off" class="field h-12 bg-bg text-end font-bold uppercase" /></label>
	{/if}
	<div class="flex gap-2.5">
		<Button class="min-h-14" onclick={() => { sale.mode = 'cart'; sale.focus(); }}>{t('back')}</Button>
		<Button kind="main" type="submit" disabled={off} class="flex-1">{method === 'mobile' ? t('money_received') : t('complete_sale')}</Button>
	</div>
</form>
