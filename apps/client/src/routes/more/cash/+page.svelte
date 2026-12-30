<script lang="ts">
	import { call } from '#lib/core.ts';
	import type { CashCheck } from '#lib/bindings/CashCheck.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { amount, app, money, parseMoney } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Page from '#lib/ui/Page.svelte';

	/** Notes and coins in main units. Other countries type one total. */
	const NOTES: Record<string, number[]> = { UG: [50000, 20000, 10000, 5000, 2000, 1000, 500, 200, 100], KE: [1000, 500, 200, 100, 50, 40, 20, 10, 5, 1], TZ: [10000, 5000, 2000, 1000, 500, 200, 100, 50], RW: [5000, 2000, 1000, 500, 100, 50, 20, 10] };
	const scale = 10 ** (app.shop?.decimals ?? 0);
	const notes = (NOTES[app.shop?.country ?? ''] ?? []).map((n) => n * scale);
	let many = $state(notes.map(() => ''));
	let other = $state('');
	let check = $state<CashCheck | null>(null);
	let leave = $state(amount(app.shop?.float_amount ?? 0));
	let note = $state('');
	let bank = $state<number | null>(null);

	const counted = $derived(notes.reduce((s, n, i) => s + n * Number(many[i]), 0) + (parseMoney(other) ?? 0));
	const gap = $derived(check ? counted - check.expected : 0);
	const keep = $derived(parseMoney(leave));
	const compare = async () => (check = await attempt(() => asOwner(t('why_cash'), () => call('cash_check', {}))));
	const close = async () => (bank = await attempt(() => asOwner(t('why_cash'), () => call('day_close', { counted, leave: keep ?? 0, note }))));
</script>

<Page title={t('cash_up')}>
	<div class="card overflow-x-auto">
		<table class="rows">
			<thead><tr><th scope="col">{t('notes_coins')}</th><th scope="col">{t('how_many')}</th><th scope="col">{t('amount')}</th></tr></thead>
			<tbody>
				{#each notes as n, i (n)}<tr><th scope="row"><b>{money(n)}</b></th><td data-label={t('how_many')}><input class="field w-28 text-end font-bold" inputmode="numeric" disabled={!!check} aria-label={t('how_many_of', { note: money(n) })} bind:value={() => many[i], (v) => (many[i] = v.replace(/\D/g, '').slice(0, 5))} /></td><td data-label={t('amount')}>{money(n * Number(many[i]))}</td></tr>{/each}
				<tr><th scope="row"><b>{notes.length ? t('other_cash') : t('cash_counted')}</b></th><td></td><td data-label={t('amount')}><input class="field w-44 text-end font-bold" inputmode="decimal" disabled={!!check} aria-label={notes.length ? t('other_cash') : t('cash_counted')} bind:value={other} /></td></tr>
			</tbody>
		</table>
	</div>
	{#snippet side()}
		{#if bank !== null}
			<Done tag={t('day_closed')} label={t('take_to_bank')} big={money(bank)}><p class="text-muted">{t('stays_in_drawer', { money: money(keep ?? 0) })}</p>{#snippet actions()}<Button kind="main" href="/">{t('go_to_sell')}</Button>{/snippet}</Done>
		{:else if !check}
			<div class="flex flex-1 flex-col gap-3.5 p-5 md:p-6"><span class="text-muted">{t('cash_counted')}</span><strong class="text-[2.5rem] leading-none tabular-nums">{money(counted)}</strong><p class="text-muted">{t('cash_help')}</p><Button kind="main" class="mt-auto" onclick={compare}>{t('finish_counting')}</Button></div>
		{:else}
			<div class="flex flex-1 flex-col gap-3 p-5 md:p-6">
				<h2>{t('compared_sales')}</h2>
				<dl class="grid grid-cols-2 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted"><dt>{t('started_with')}</dt><dd>{money(check.float_amount)}</dd><dt>{t('cash_sales')}</dt><dd>{money(check.sales)}</dd><dt>{t('refunds')}</dt><dd>{money(-check.refunds)}</dd><dt>{t('should_be')}</dt><dd>{money(check.expected)}</dd><dt>{t('counted')}</dt><dd>{money(counted)}</dd></dl>
				<p role="status" class="note font-bold {gap ? 'bg-warn-bg text-warn' : 'bg-good-bg text-good'}">{gap === 0 ? t('exactly_right') : gap < 0 ? t('short_by', { money: money(-gap) }) : t('over_by', { money: money(gap) })}</p>
				{#if gap}<label class="flex flex-col gap-1"><span class="font-semibold">{t('what_happened')}</span><input class="field" bind:value={note} /></label>{/if}
				<label class="flex items-center justify-between gap-3"><span>{t('leave_tomorrow')}</span><input class="field w-36 text-end font-bold" inputmode="decimal" bind:value={leave} /></label>
				<div class="mt-auto flex flex-col gap-2.5"><Button kind="main" disabled={(gap !== 0 && !note.trim()) || keep === null || keep > counted} onclick={close}>{t('close_day')}</Button><Button onclick={() => (check = null)}>{t('count_again')}</Button></div>
			</div>
		{/if}
	{/snippet}
</Page>
