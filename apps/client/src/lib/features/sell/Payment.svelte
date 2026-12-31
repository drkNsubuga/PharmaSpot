<script lang="ts">
	import { untrack } from 'svelte';
	import { amount, handedOver, money, parseMoney, tidyMoney } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { methodName } from '../../units.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import MoneyField from '../../ui/MoneyField.svelte';
	import TwoParts from '../../ui/TwoParts.svelte';
	import type { Sale } from './sale.svelte.ts';
	let { sale, total }: { sale: Sale; total: number } = $props();

	const ONE = ['cash', 'mobile', 'card'];
	/** Cash always comes first, because only cash can have change. */
	const TWO = ['cash mobile', 'cash card', 'mobile card'];
	/** One way of paying, or two with a space between them. */
	let way = $state('cash');
	const ways = $derived(way.split(' '));
	const two = $derived(ways.length > 1);
	/** What each of the two ways pays. */
	let parts = $state<number[] | null>(null);

	let given = $state(untrack(() => tidyMoney(sale.early ?? '')));
	let reference = $state('');
	let busy = $state(false);
	let cashBox = $state<HTMLInputElement>();
	let idBox = $state<HTMLInputElement>();
	let partBox = $state<HTMLInputElement>();
	$effect(() => {
		(two ? (untrack(() => parts) && idBox) || partBox : cashBox || idBox)?.focus();
		sale.early = null;
	});

	/** What has to be paid in cash. */
	const due = $derived(two ? (parts?.[0] ?? 0) : total);
	/** With two ways, an empty box means that the cash was exact. */
	const cash = $derived(two && !given ? due : (parseMoney(given) ?? 0));
	const short = $derived(given !== '' && cash < due);
	const off = $derived(busy || (two && !parts) || (ways.includes('cash') && cash < due) || (ways.includes('mobile') && reference.trim().length < 6));

	const quick = $derived(handedOver(total));

	/** The cash that was typed already stays: often that is why the customer pays the rest in another way. */
	function split() {
		if (two) [way, parts, given] = [ways[0], null, ''];
		else {
			const typed = way === 'cash' ? (parseMoney(given) ?? 0) : 0;
			if (typed > 0 && typed < total) [parts, given] = [[typed, total - typed], ''];
			way = way === 'card' ? 'cash card' : 'cash mobile';
		}
	}

	async function finish(e: SubmitEvent) {
		e.preventDefault();
		if (off) return;
		busy = true;
		const id = (method: string) => (method === 'mobile' ? reference : '');
		await sale.finish({
			method: ways[0],
			given: ways[0] === 'cash' ? cash : 0,
			reference: id(ways[0]),
			...(two && parts && { part: { method: ways[1], amount: parts[1], reference: id(ways[1]) } })
		});
		busy = false;
	}
</script>

<form class="flex flex-col gap-3" onsubmit={finish}>
	<Chips label={t('how_paid')} options={(two ? TWO : ONE).map((w) => [w, w.split(' ').map(methodName).join(' + ')])} value={way} pick={(w) => { if (w.split(' ')[0] !== ways[0]) parts = null; way = w; }} fill />
	{#if two}
		{#key ways[0]}<TwoParts {total} names={ways.map(methodName)} most={[total - 1, total - 1]} wrong={t('pay_parts_wrong', { money: money(total) })} bind:parts bind:input={partBox} />{/key}
	{/if}
	{#if ways[0] === 'cash'}
		{#if !two}
			<div class="flex gap-2">
				{#each quick as n (n)}
					<button type="button" onclick={() => { given = amount(n); cashBox?.focus(); }} class="min-h-11 min-w-0 flex-1 rounded-xl bg-tint px-1 font-bold active:scale-[0.98] motion-reduce:active:scale-100 tabular-nums">{n === total ? t('exact') : ltr(amount(n))}</button>
				{/each}
			</div>
		{/if}
		<label class="flex items-center gap-3"><span class="shrink-0">{t('cash_received')}</span><MoneyField bind:input={cashBox} bind:value={given} big class="flex-1" /></label>
		<div class="flex items-baseline justify-between"><span>{short ? t('still_to_pay') : t('change')}</span><strong data-testid="change" class="text-2xl tabular-nums">{money(short ? due - cash : two && !parts ? 0 : Math.max(0, cash - due))}</strong></div>
	{/if}
	{#if ways.includes('mobile')}
		<p class="note bg-warn-bg text-warn"><b>{t('mobile_check_title')}</b> {t('mobile_check')}</p>
		<label class="flex items-center gap-3"><span class="shrink-0">{t('transaction_id')}</span><input bind:this={idBox} bind:value={reference} autocomplete="off" class="field h-12 bg-bg text-end font-bold uppercase" /></label>
	{/if}
	<div class="flex gap-2.5">
		<Button class="min-h-14" onclick={() => { sale.mode = 'cart'; sale.focus(); }}>{t('back')}</Button>
		<Button kind="main" type="submit" disabled={off} class="flex-1">{ways.includes('mobile') ? t('money_received') : t('complete_sale')} <kbd aria-hidden="true">Enter</kbd></Button>
	</div>
	{#if total > 1}<Button kind="quiet" onclick={split}>{two ? t('pay_one_way') : t('pay_two_ways')}</Button>{/if}
</form>
