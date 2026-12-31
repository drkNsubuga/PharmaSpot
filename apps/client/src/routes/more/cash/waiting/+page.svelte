<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import type { CashWaiting } from '#lib/bindings/CashWaiting.ts';
	import Compared from '#lib/features/cash/Compared.svelte';
	import { asOwner, ownerDid } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, clockTime, longDay, money } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	/** Oldest first. Each day is compared by itself, in this order. */
	let list = $state<CashWaiting[] | null>(null);
	let note = $state('');
	let left = $state(0);
	const now = $derived(list?.[0]);
	const load = async () => (list = await attempt(() => asOwner(t('why_cash'), () => call('cash_waiting', {}))));
	onMount(async () => {
		if (!(await load())) goto('/more');
	});
	async function approve(c: CashWaiting) {
		if (!(await ownerDid(t('why_cash'), () => call('cash_approve', { id: c.id, note })))) return;
		[note, left] = ['', c.counted];
		await load();
		await app.refresh();
	}
</script>

<Page title={t('cash_waiting_title')} sub={list && list.length > 1 ? t('cash_waiting', { count: ltr(list.length) }) : undefined}>
	{#if now}
		<section class="card flex max-w-xl flex-col gap-4 p-5" aria-labelledby="day">
			<h2 id="day">{longDay(now.at)}, {clockTime(now.at)}</h2>
			{#if now.note}<p class="note bg-soft"><b>{t('cash_said')}</b> {ltr(now.note)}</p>{/if}
			<Compared check={now.check} counted={now.counted} />
			{#if now.counted !== now.check.expected}<label class="flex flex-col gap-1"><span class="font-semibold">{t('what_happened')}</span><input class="field" bind:value={note} maxlength="300" /></label>{/if}
			<Button kind="main" disabled={now.counted !== now.check.expected && !note.trim() && !now.note} onclick={() => approve(now)}>{t('cash_close_one')}</Button>
		</section>
	{:else if list}
		<Note tone="good" title={t('cash_all_closed')}>{left ? t('cash_still_there', { money: money(left) }) : ''}</Note>
		<div class="flex flex-wrap gap-2.5"><Button href="/more/drawer">{t('drawer')}</Button><Button href="/more/cash">{t('cash_up')}</Button><Button href="/">{t('go_to_sell')}</Button></div>
	{/if}
</Page>
