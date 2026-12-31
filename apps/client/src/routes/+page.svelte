<script lang="ts">
	import { onMount } from 'svelte';
	import { onScan } from '#lib/scanner.ts';
	import { lockOwner } from '#lib/owner.svelte.ts';
	import { app, money } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import { sale } from '#lib/features/sell/sale.svelte.ts';
	import { printReceipt } from '#lib/features/sell/print.svelte.ts';
	import { methodName } from '#lib/units.ts';
	import CartPanel from '#lib/features/sell/CartPanel.svelte';
	import Results from '#lib/features/sell/Results.svelte';
	import Button from '#lib/ui/Button.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import SearchField from '#lib/ui/SearchField.svelte';

	/** On a phone the sale opens as a sheet from the total at the bottom. */
	let opened = $state(false);
	const empty = $derived(sale.mode === 'cart' && !sale.lines.length && !sale.choosing);
	const sheet = $derived(opened && !empty);
	$effect(() => {
		if (empty) opened = false; // so the next product does not open it by surprise
	});
	const view = () => { opened = true; requestAnimationFrame(() => back?.focus()); };
	const close = () => { opened = false; if (sale.mode === 'pay') sale.mode = 'cart'; };
	let back = $state<HTMLElement>();
	let input = $state<HTMLInputElement>();
	// On a phone the keyboard would cover the products, so it opens only when tapped.
	sale.focus = () => matchMedia('(pointer: fine)').matches && input?.focus();

	onMount(() => {
		lockOwner();
		sale.open();
		return onScan((code) => sale.scan(code));
	});

	function keys(e: KeyboardEvent) {
		if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
		e.preventDefault();
		sale.selected = Math.max(-1, Math.min(sale.results.length - 1, sale.selected + (e.key === 'ArrowDown' ? 1 : -1)));
	}
	function shortcuts(e: KeyboardEvent) {
		if (sale.early !== null && (/^[\d.,]$/.test(e.key) || e.key === 'Enter')) {
			e.preventDefault();
			if (e.key !== 'Enter') sale.early += e.key;
			return;
		}
		// Typing anywhere searches, so no letter is lost after a click on a button.
		const typing = e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey;
		const free = !(e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement || e.target instanceof HTMLTextAreaElement);
		if (typing && free && sale.mode !== 'pay' && !document.querySelector('dialog[open]')) input?.focus();
		if (e.key === 'F9') {
			e.preventDefault();
			sale.startPay();
		}
	}
</script>

<svelte:window onkeydowncapture={shortcuts} />

<Page title={t('nav_sell')} hideTitle sideLabel={t('current_sale')} wide {sheet}>
	<div class="flex gap-2.5">
		<SearchField bind:value={sale.query} bind:input label={t('sell_search')} oninput={() => sale.search()} onsubmit={() => sale.submit()} onkeydown={keys} />
		<Button href="/refund" class="min-h-13 bg-surface">{t('receipts')}</Button>
	</div>
	{#if sale.message}
		<Note tone={sale.message.tone} title={sale.message.title} action={sale.message.action} onaction={sale.message.run}>{sale.message.text}</Note>
	{:else}
		<Note title={t('ready')}>{t('ready_help')}</Note>
	{/if}
	<Results {sale} />
	{#if sale.lines.length || app.held}
		<div class="sticky bottom-0 -mx-3.5 -mb-3.5 border-t border-line bg-surface p-3 md:hidden">
			{#if sale.lines.length}
				<Button kind="main" onclick={view} class="flex w-full items-center gap-3"><span>{t('items', { count: sale.lines.length })}</span><span class="flex-1 text-end tabular-nums" data-testid="bar-total">{money(sale.quote?.total ?? 0)}</span><span>{t('view_sale')}</span></Button>
			{:else}<Button class="w-full" onclick={async () => { await sale.resume(); if (sale.choosing) view(); }}>{t('resume', { count: app.held })}</Button>{/if}
		</div>
	{/if}

	{#snippet side()}
		<div class="border-b border-line p-2 md:hidden"><button bind:this={back} type="button" class="min-h-11 px-3 font-semibold text-brand" onclick={close}>{t('back_to_products')}</button></div>
		{#if sale.mode === 'done' && sale.receipt}
			{const r = $derived(sale.receipt)}
			<Done tag={t('sale_complete')} label={r.change ? t('give_change') : t('no_change')} big={money(r.change)}>
				<dl class="grid grid-cols-2 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted">
					<dt>{t('total')}</dt><dd>{money(r.total)}</dd>
					{#each r.paid as p (p.method)}<dt>{methodName(p.method)}</dt><dd>{money(p.given)}</dd>{/each}
					{#if r.discount}<dt>{t('discount')}</dt><dd>{money(r.discount)}</dd>{/if}
					<dt>{t('receipt')}</dt><dd>{ltr(r.number)}</dd>
				</dl>
				{#snippet actions()}
					<p class="text-muted">{t('change_stays')}</p>
					<Button onclick={() => printReceipt(r)}>{t('print_receipt')}</Button>
					{#if app.held}<Button onclick={() => sale.resume()}>{t('resume', { count: app.held })}</Button>{/if}
					<Button kind="main" onclick={() => { sale.clear(); sale.focus(); }}>{t('next_sale')}</Button>
				{/snippet}
			</Done>
		{:else}
			<CartPanel {sale} />
		{/if}
	{/snippet}
</Page>
