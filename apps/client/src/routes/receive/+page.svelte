<script lang="ts">
	import { onMount } from 'svelte';
	import { call } from '#lib/core.ts';
	import type { Delivery } from '#lib/bindings/Delivery.ts';
	import Approve from '#lib/features/delivery/Approve.svelte';
	import CountForm from '#lib/features/delivery/CountForm.svelte';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, clockTime, shortDay } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let list = $state<Delivery[]>([]);
	let opened = $state<Delivery | null>(null);
	let counting = $state<Delivery | null | undefined>(null);
	let message = $state('');
	let form = $state(0);

	async function load() {
		list = (await attempt(() => call('deliveries', {}))) ?? [];
		await app.refresh();
	}
	onMount(load);

	/** Costs are only sent to the screen after the PIN. */
	async function open(d: Delivery) {
		message = '';
		if (d.status === 'recount') {
			counting = d;
			form++;
			return;
		}
		if (!(await ownerDid(t('why_approve')))) return;
		await load();
		opened = list.find((x) => x.id === d.id) ?? null;
	}
	async function finished(text: string) {
		opened = counting = null;
		message = text;
		form++;
		await load();
	}
</script>

<Page title={opened ? t('approve_delivery') : t('nav_receive')} sub={opened ? `${opened.supplier}, ${opened.invoice}` : t('receive_sub')} sideLabel={t('waiting_deliveries')}>
	{#if message}<Note tone="good">{message}</Note>{/if}
	{#if opened}
		{#key opened.id}<Approve delivery={opened} approved={() => finished(t('delivery_added'))} recount={() => finished(t('delivery_sent_back'))} />{/key}
	{:else}
		{#key form}<CountForm again={counting ?? null} sent={() => finished(t('delivery_waiting'))} />{/key}
	{/if}
	{#snippet side()}
		<div class="flex flex-1 flex-col gap-3 p-5 md:p-6">
			<h2>{t('waiting_deliveries')}</h2>
			{#each list as d (d.id)}
				<button type="button" onclick={() => open(d)} class="flex flex-col rounded-xl border-[1.5px] px-4 py-3 text-start {opened?.id === d.id ? 'border-brand bg-soft' : 'border-edge'}">
					<b>{d.supplier}</b><span class="text-muted">{shortDay(d.counted_at)}, {clockTime(d.counted_at)} · {t('products_count', { count: ltr(d.lines.length) })}</span>
					<span class="font-semibold {d.status === 'recount' ? 'text-warn' : 'text-brand'}">{d.status === 'recount' ? t('count_again') : t('owner_check')}</span>
				</button>
			{:else}<p class="text-muted">{t('no_deliveries')}</p>{/each}
			{#if opened}<Button class="mt-auto" onclick={() => (opened = null)}>{t('back')}</Button>{:else}<p class="mt-auto text-muted">{t('count_not_invoice')}</p>{/if}
		</div>
	{/snippet}
</Page>
