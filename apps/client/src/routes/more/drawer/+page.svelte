<script lang="ts">
	import { onMount } from 'svelte';
	import { call } from '#lib/core.ts';
	import type { CashMove } from '#lib/bindings/CashMove.ts';
	import CashLines from '#lib/features/cash/CashLines.svelte';
	import { attempt } from '#lib/problem.svelte.ts';
	import { money, parseMoney } from '#lib/shop.svelte.ts';
	import { t, type Key } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import MoneyField from '#lib/ui/MoneyField.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	const REASONS = { out: ['expense', 'supplier', 'bank', 'owner'], in: ['change', 'other'] };
	let way = $state<'out' | 'in'>('out');
	let kind = $state('');
	let value = $state('');
	let note = $state('');
	let saved = $state('');
	let moves = $state<CashMove[]>([]);
	/** Stays the same until it is saved, so pressing twice saves once. */
	let id = crypto.randomUUID();

	const amount = $derived(parseMoney(value));
	const must = $derived(kind === 'expense' || kind === 'other');
	const load = async () => (moves = (await attempt(() => call('cash_moves', {}))) ?? moves);
	onMount(load);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!amount) return;
		const done = await attempt(async () => (await call('cash_move', { input: { id, kind, amount, note } }), true));
		if (!done) return;
		saved = t('drawer_saved', { reason: t(`cash_${kind}` as Key), money: money(amount) });
		[id, kind, value, note] = [crypto.randomUUID(), '', '', ''];
		await load();
	}
	async function undo(line: string) {
		saved = '';
		await attempt(() => call('cash_undo', { id: line }));
		await load();
	}
</script>

<Page title={t('drawer')} sideLabel={t('drawer_since')} wide>
	{#if saved}<Note tone="good">{saved}</Note>{/if}
	<form onsubmit={save} class="card flex max-w-2xl flex-col gap-5 p-5">
		<Chips label={t('drawer')} options={[['out', t('money_out')], ['in', t('money_in')]]} bind:value={way} pick={() => (kind = '')} fill />
		<div class="flex flex-col gap-1.5"><span class="font-semibold">{t('drawer_why')}</span><Chips label={t('drawer_why')} options={REASONS[way].map((k) => [k, t(`cash_${k}` as Key)] as [string, string])} bind:value={kind} /></div>
		<label class="flex flex-col gap-1.5"><span class="font-semibold">{t('amount')}</span><MoneyField big class="max-w-64" bind:value /></label>
		<label class="flex flex-col gap-1.5"><span class="font-semibold">{kind === 'expense' ? t('drawer_for') : kind === 'other' ? t('drawer_from') : t('drawer_note')}</span><input class="field" bind:value={note} maxlength="300" autocomplete="off" /></label>
		<Button kind="main" type="submit" disabled={!kind || !amount || (must && !note.trim())}>{t('drawer_save')}</Button>
	</form>
	{#snippet side()}
		<div class="flex flex-1 flex-col gap-3 p-5 md:p-6">
			<h2>{t('drawer_since')}</h2>
			{#if moves.length}<CashLines {moves} {undo} />{:else}<p>{t('drawer_none')}</p>{/if}
			<p class="mt-auto pt-3 text-muted">{t('drawer_seen')}</p>
		</div>
	{/snippet}
</Page>
