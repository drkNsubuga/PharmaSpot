<script lang="ts">
	import { saveSheet } from '../../core.ts';
	import { asOwner } from '../../owner.svelte.ts';
	import { attempt } from '../../problem.svelte.ts';
	import { t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import Note from '../../ui/Note.svelte';
	import { order } from './words.ts';

	let period = $state('month');
	let [from, to] = $state(['', '']);
	let [busy, saved] = $state([false, false]);

	export async function save(what: string) {
		[busy, saved] = [true, false];
		saved = !!(await attempt(() => asOwner(t('why_sheet_out'), () => saveSheet(order(what, period, from, to)))));
		busy = false;
	}
</script>

{#if busy}<Note>{t('sheet_saving')}</Note>{:else if saved}<Note tone="good">{t('sheet_saved')}</Note>{/if}
<section class="card flex max-w-3xl flex-col items-start gap-3 p-5" aria-labelledby="out">
	<h2 id="out">{t('sheet_out')}</h2>
	<p>{t('sheet_out_help')}</p>
	<div class="flex flex-wrap gap-2.5"><Button disabled={busy} onclick={() => save('products')}>{t('sheet_products')}</Button><Button disabled={busy} onclick={() => save('stock')}>{t('sheet_stock')}</Button></div>
	<div class="mt-2 flex w-full flex-col items-start gap-3 border-t border-line pt-4">
		<Chips label={t('sheet_period')} options={[['month', t('sheet_month')], ['last_month', t('sheet_last_month')], ['days', t('sheet_days')]]} bind:value={period} />
		{#if period === 'days'}
			<div class="flex flex-wrap gap-3">
				<label class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('sheet_from')}</span><input class="field" type="date" bind:value={from} max={to || undefined} /></label>
				<label class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('sheet_to')}</span><input class="field" type="date" bind:value={to} min={from || undefined} /></label>
			</div>
		{/if}
		<Button disabled={busy || (period === 'days' && !(from && to))} onclick={() => save('sales')}>{t('sheet_sales')}</Button>
	</div>
</section>
