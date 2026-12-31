<script lang="ts">
	import { untrack } from 'svelte';
	import type { Batch } from '../../bindings/Batch.ts';
	import type { Product } from '../../bindings/Product.ts';
	import { call } from '../../core.ts';
	import { ownerDid } from '../../owner.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { unitName } from '../../units.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import Stepper from '../../ui/Stepper.svelte';
	import { packs } from './packs.ts';

	type Props = { product: Product; batch: Batch; done: () => void; close: () => void };
	let { product, batch, done, close }: Props = $props();
	/** Whole strips when the batch has only whole strips, otherwise single tablets. Everything is chosen at first. */
	const start = untrack(() => (product.units[1] && batch.qty % product.units[1].size === 0 ? 1 : 0));
	let unit = $state(start);
	let qty = $state(untrack(() => batch.qty / product.units[start].size));
	let reason = $state<string | null>(untrack(() => (batch.recalled ? 'recalled' : batch.expired ? 'expired' : null)));
	const size = $derived(product.units[unit].size);
	const most = $derived(Math.floor(batch.qty / size));

	async function go() {
		const args = { batch: batch.id, qty: qty * size, reason: reason! };
		if (await ownerDid(t('why_throw'), () => call('dispose', args))) done();
	}
</script>

<div class="note flex flex-col gap-3 bg-warn-bg">
	<b class="text-warn">{t('throw_title', { batch: batch.code ? ltr(batch.code) : t('batch_unknown') })}</b>
	<div class="flex flex-wrap items-center gap-2">
		<Stepper value={qty} max={most} name={ltr(product.name)} change={(n) => (qty = Math.max(1, n))} />
		{#if product.units.length > 1}<Chips label={t('unit_of', { name: ltr(product.name) })} options={product.units.map((u, k) => [k, unitName(u.name)] as [number, string]).filter(([k]) => batch.qty >= product.units[k].size)} value={unit} pick={(u) => { unit = u; qty = Math.floor(batch.qty / product.units[u].size); }} />{:else}<b>{unitName(product.units[0].name)}</b>{/if}
	</div>
	<Chips label={t('why')} options={[['expired', t('alert_expired')], ['damaged', t('reason_damaged')], ['recalled', t('recalled')]]} bind:value={reason} />
	<p>{t('throw_help')}</p>
	<div class="flex gap-2"><Button onclick={close}>{t('back')}</Button><Button kind="main" class="flex-1" disabled={!reason} aria-label="{t('throw_away')} {packs(product, qty * size)}" onclick={go}>{t('throw_away')}</Button></div>
</div>
