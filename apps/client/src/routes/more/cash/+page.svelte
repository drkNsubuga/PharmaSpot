<script module lang="ts">
	/** What was counted stays while somebody writes down a forgotten expense. */
	let kept = { many: [] as string[], other: '' };
</script>

<script lang="ts">
	import { goto } from '$app/navigation';
	import Compared from '#lib/features/cash/Compared.svelte';
	import { call } from '#lib/core.ts';
	import type { CashCheck } from '#lib/bindings/CashCheck.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { amount, app, money, notes, parseMoney } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Done from '#lib/ui/Done.svelte';
	import MoneyField from '#lib/ui/MoneyField.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	const list = notes();
	let many = $state(list.map((_, i) => kept.many[i] ?? ''));
	let other = $state(kept.other);
	$effect(() => {
		kept = { many: [...many], other };
	});
	let check = $state<CashCheck | null>(null);
	let leave = $state(amount(app.shop?.float_amount ?? 0));
	let note = $state('');
	let bank = $state<number | null>(null);

	const counted = $derived(list.reduce((s, n, i) => s + n * Number(many[i]), 0) + (parseMoney(other) ?? 0));
	const gap = $derived(check ? counted - check.expected : 0);
	const keep = $derived(parseMoney(leave));
	/** Without the owner: the count is kept, and nobody hears whether it is right. */
	let alone = $state(false);
	let sent = $state<number | null>(null);
	const id = crypto.randomUUID();
	async function send() {
		if (!(await attempt(async () => (await call('cash_send', { id, counted, note }), true)))) return;
		sent = counted;
		[many, other] = [list.map(() => ''), ''];
		await app.refresh();
	}
	/** Older counts come first, each compared with its own day. */
	const compare = async () => (app.cashWaiting ? goto('/more/cash/waiting') : (check = await attempt(() => asOwner(t('why_cash'), () => call('cash_check', {})))));
	async function close() {
		bank = await attempt(() => asOwner(t('why_cash'), () => call('day_close', { counted, leave: keep ?? 0, note })));
		if (bank !== null) [many, other] = [list.map(() => ''), '']; // the next count starts empty
	}
</script>

<Page title={t('cash_up')}>
	{#snippet tools()}<Button href="/more/drawer">{t('drawer')}</Button>{/snippet}
	{#if app.cashWaiting}<Note tone="warn" action={t('cash_compare')} onaction={() => goto('/more/cash/waiting')}>{t('cash_waiting', { count: ltr(app.cashWaiting) })}</Note>{/if}
	<div class="card overflow-x-auto">
		<table class="rows">
			<thead><tr><th scope="col">{t('notes_coins')}</th><th scope="col">{t('how_many')}</th><th scope="col">{t('amount')}</th></tr></thead>
			<tbody>
				{#each list as n, i (n)}<tr><th scope="row"><b>{money(n)}</b></th><td data-label={t('how_many')}><input class="field w-28 text-end font-bold" inputmode="numeric" disabled={!!check} aria-label={t('how_many_of', { note: money(n) })} bind:value={() => many[i], (v) => (many[i] = v.replace(/\D/g, '').slice(0, 5))} /></td><td data-label={t('amount')}>{money(n * Number(many[i]))}</td></tr>{/each}
				<tr><th scope="row"><b>{list.length ? t('other_cash') : t('cash_counted')}</b></th><td></td><td data-label={t('amount')}><MoneyField class="w-44" disabled={!!check} label={list.length ? t('other_cash') : t('cash_counted')} bind:value={other} /></td></tr>
			</tbody>
		</table>
	</div>
	{#snippet side()}
		{#if bank !== null}
			<Done tag={t('day_closed')} label={t('take_to_bank')} big={money(bank)}><p class="text-muted">{t('stays_in_drawer', { money: money(keep ?? 0) })}</p>{#snippet actions()}<Button kind="main" href="/">{t('go_to_sell')}</Button>{/snippet}</Done>
		{:else if sent !== null}
			<Done tag={t('cash_sent')} label={t('cash_counted')} big={money(sent)}><p>{t('cash_sent_help')}</p>{#snippet actions()}<Button kind="main" href="/">{t('go_to_sell')}</Button>{/snippet}</Done>
		{:else if alone}
			<div class="flex flex-1 flex-col gap-3.5 p-5 md:p-6"><h2>{t('cash_alone')}</h2><strong class="text-[2.5rem] leading-none tabular-nums">{money(counted)}</strong><p>{t('cash_alone_help')}</p><label class="flex flex-col gap-1"><span class="font-semibold">{t('cash_tell')}</span><input class="field" bind:value={note} maxlength="300" /></label><div class="mt-auto flex flex-col gap-2.5"><Button kind="main" disabled={!many.some(Boolean) && !other} onclick={send}>{t('cash_send')}</Button><Button onclick={() => (alone = false)}>{t('back')}</Button></div></div>
		{:else if !check}
			<div class="flex flex-1 flex-col gap-3.5 p-5 md:p-6"><span class="text-muted">{t('cash_counted')}</span><strong class="text-[2.5rem] leading-none tabular-nums">{money(counted)}</strong><p class="text-muted">{t('cash_help')}</p><div class="mt-auto flex flex-col gap-2.5"><Button kind="main" onclick={compare}>{t('finish_counting')}</Button><Button onclick={() => (alone = true)}>{t('cash_alone')}</Button></div></div>
		{:else}
			<div class="flex flex-1 flex-col gap-3 p-5 md:p-6">
				<h2>{t('compared_sales')}</h2>
				<Compared {check} {counted} />
				{#if gap}<p class="text-muted">{t('drawer_missing')} <a href="/more/drawer" class="font-semibold text-brand underline underline-offset-4">{t('drawer_write')}</a></p>{/if}
				{#if gap}<label class="flex flex-col gap-1"><span class="font-semibold">{t('what_happened')}</span><input class="field" bind:value={note} /></label>{/if}
				<label class="flex items-center justify-between gap-3"><span>{t('leave_tomorrow')}</span><MoneyField class="w-40" bind:value={leave} /></label>
				<div class="mt-auto flex flex-col gap-2.5"><Button kind="main" disabled={(gap !== 0 && !note.trim()) || keep === null || keep > counted} onclick={close}>{t('close_day')}</Button><Button onclick={() => (check = null)}>{t('count_again')}</Button></div>
			</div>
		{/if}
	{/snippet}
</Page>
