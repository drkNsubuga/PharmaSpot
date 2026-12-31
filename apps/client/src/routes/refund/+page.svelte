<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { call } from '#lib/core.ts';
	import type { Paid } from '#lib/bindings/Paid.ts';
	import type { Receipt } from '#lib/bindings/Receipt.ts';
	import type { RefundDone } from '#lib/bindings/RefundDone.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { onScan } from '#lib/scanner.ts';
	import { clockTime, dayMonth, money } from '#lib/shop.svelte.ts';
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import { printReceipt } from '#lib/features/sell/print.svelte.ts';
	import { methodName, unitLow } from '#lib/units.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Page from '#lib/ui/Page.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';
	import Stepper from '#lib/ui/Stepper.svelte';
	import TwoParts from '#lib/ui/TwoParts.svelte';

	let query = $state('');
	let list = $state<Receipt[]>([]);
	let receipt = $state<Receipt | null>(null);
	let back = $state<Record<string, number>>({});
	let reason = $state<string | null>(null);
	let shelf = $state(false);
	let done = $state<RefundDone | null>(null);

	const load = async () => (list = (await attempt(() => call('receipts', { query }))) ?? []);
	async function find(code: string) {
		query = code;
		await load();
		if (list.length === 1) pick(list[0]);
	}
	onMount(() => {
		find(page.url.searchParams.get('find') ?? '');
		return onScan(find);
	});
	function pick(r: Receipt) {
		receipt = r;
		back = {};
		reason = done = null;
		shelf = false;
	}
	const lines = $derived(Object.entries(back).filter(([, qty]) => qty > 0).map(([line_id, qty]) => ({ line_id, qty })));
	/** The core works out the exact amount again; this is what the person sees first. */
	const total = $derived(receipt?.lines.reduce((s, l) => {
		const part = (n: number) => Math.floor((l.net * n) / l.qty);
		return s + part(l.returned + (back[l.id] ?? 0)) - part(l.returned);
	}, 0) ?? 0);
	const unsafe = $derived(reason === 'damaged' || reason === 'recalled');
	/** What can still go back in each way. There is a choice only when that is possible in more than one. */
	const left = $derived(receipt?.paid.map((p) => p.amount - p.returned) ?? []);
	const choice = $derived(total > 0 && left.filter((n) => n > 0).length > 1);
	/** The same suggestion as in the core: one way if that is enough, cash first. Typing replaces it until the total changes. */
	let parts = $derived.by<number[] | null>(() => {
		const one = left.findIndex((n) => n >= total);
		return one < 0 ? [left[0], total - left[0]] : left.map((_, i) => (i === one ? total : 0));
	});
	const label = (w: Paid) => (w.method === 'cash' ? t('give_back_cash') : t('send_back_method', { method: methodName(w.method) }));

	async function refund() {
		const ways = receipt!.paid.map((p, i) => ({ method: p.method, amount: parts![i] })).filter((w) => w.amount > 0);
		const input = { sale_id: receipt!.id, lines, reason: reason!, to_shelf: shelf, ways };
		done = await attempt(() => asOwner(t('why_refund', { money: money(total) }), () => call('refund', { input })));
		if (done) load();
	}
</script>

<Page title={t('refund')} sideLabel={t('refund')}>
	{#snippet tools()}{#if receipt}<Button onclick={() => receipt && printReceipt(receipt, undefined, true)}>{t('print_receipt')}</Button>{/if}<Button href="/">{t('go_to_sell')}</Button>{/snippet}
	<div class="flex"><SearchField bind:value={query} label={t('receipt_search')} oninput={load} onsubmit={() => list.length === 1 && pick(list[0])} /></div>
	<div class="flex flex-wrap gap-2.5" role="group" aria-label={t('receipts')}>
		{#each list.slice(0, 6) as r (r.id)}
			<button type="button" aria-pressed={r.id === receipt?.id} onclick={() => pick(r)} class="flex grow basis-56 flex-col rounded-xl border-[1.5px] px-3.5 py-2.5 text-start {r.id === receipt?.id ? 'border-brand bg-soft text-brand' : 'border-edge bg-surface'}">
				<b>{ltr(r.number)}</b><span class="text-[0.9375rem]">{dayMonth(r.at)}, {clockTime(r.at)} · {money(r.total)} · {r.paid.map((p) => methodName(p.method)).join(' + ')}</span>
				{#if r.refunded}<span class="text-sm font-semibold">{t('refunded', { money: money(r.refunded) })}</span>{/if}
			</button>
		{:else}<p class="p-3">{query ? t('no_receipt_match') : t('no_receipts')}</p>{/each}
	</div>
	{#if receipt}
		<div class="card overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col" class="w-[44%]">{t('coming_back')}</th><th scope="col">{t('sold')}</th><th scope="col">{t('price_paid')}</th><th scope="col">{t('return')}</th></tr></thead>
				<tbody>
					{#each receipt.lines as l (l.id)}
						<tr><th scope="row"><b>{ltr(l.name)}</b></th><td data-label={t('sold')}>{ltr(l.qty - l.returned)} {unitLow(l.unit)}</td><td data-label={t('price_paid')}>{money(l.net)}</td><td data-label={t('return')}><Stepper value={back[l.id] ?? 0} min={0} max={l.qty - l.returned} name={ltr(l.name)} change={(n) => (back[l.id] = Math.max(0, n))} /></td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
	{#snippet side()}
		{#if done}
			<Done tag={t('refund_recorded')} label={label(done.ways[0])} big={money(done.ways[0].amount)}>
				{#each done.ways.slice(1) as w (w.method)}<p class="flex flex-col gap-1.5 rounded-[1.25rem] bg-good-bg px-6 py-4 text-good"><span class="text-lg">{label(w)}</span><strong class="text-[2rem] leading-[1.1] tracking-tight tabular-nums">{money(w.amount)}</strong></p>{/each}
				<p class="text-muted">{t('refund_note')}</p>
				{#snippet actions()}<Button kind="main" href="/">{t('go_to_sell')}</Button>{/snippet}
			</Done>
		{:else}
			<div class="flex flex-1 flex-col gap-5 p-5 md:p-6">
				<div class="flex flex-col gap-2.5"><h2>{t('why')}</h2><Chips label={t('why')} options={['wrong_item', 'changed_mind', 'damaged', 'recalled'].map((r) => [r, t(`refund_${r}` as Key)])} bind:value={reason} pick={() => (shelf = false)} /></div>
				<div class="flex flex-col gap-2.5"><h2>{t('what_happens')}</h2><Chips label={t('what_happens')} options={[[false, t('set_aside')], [true, t('back_on_shelf')]]} bind:value={shelf} off={unsafe ? [true] : []} /><p class="note bg-warn-bg text-warn">{unsafe ? t('never_sell') : shelf ? t('shelf_only_if') : t('set_aside_help')}</p></div>
				{#if receipt && choice}
					<div class="flex flex-col gap-2.5"><h2>{t('refund_how')}</h2>{#key `${receipt.id} ${total}`}<TwoParts {total} names={receipt.paid.map((p) => methodName(p.method))} most={left} notes={left.map((n) => t('refund_most', { money: money(Math.min(n, total)) }))} wrong={t('error_too_much_way')} bind:parts />{/key}</div>
				{/if}
				<div class="mt-auto flex flex-col gap-3 pt-3"><div class="flex items-baseline justify-between"><span class="text-muted">{t('to_give_back')}</span><strong data-testid="refund-total" class="text-[2rem] leading-tight tabular-nums">{money(total)}</strong></div><Button kind="main" disabled={!lines.length || !reason || !parts} onclick={refund}>{!lines.length ? t('choose_items') : !reason ? t('choose_reason') : t('refund_amount', { money: money(total) })}</Button></div>
			</div>
		{/if}
	{/snippet}
</Page>
