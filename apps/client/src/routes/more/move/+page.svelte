<script lang="ts">
	import { onMount } from 'svelte';
	import { call } from '#lib/core.ts';
	import type { V1Summary } from '#lib/bindings/V1Summary.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt } from '#lib/problem.svelte.ts';
	import { app, fullDate, money } from '#lib/shop.svelte.ts';
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import { small } from '#lib/picture.svelte.ts';
	import { sale } from '#lib/features/sell/sale.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Icon from '#lib/ui/Icon.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let found = $state<V1Summary | null>(null);
	let here = $state(false);
	let busy = $state(true);
	let done = $state(false);
	let file = $state<HTMLInputElement>();

	async function look(backup: string | null) {
		busy = true;
		const summary = await attempt(() => call('v1_read', { file: backup }));
		if (summary) [found, here] = [summary, backup === null];
		busy = false;
	}
	onMount(() => look(null));

	function chosen() {
		const picked = file?.files?.[0];
		if (!picked) return;
		busy = true;
		const reader = new FileReader();
		reader.onload = () => look(String(reader.result).split(',')[1] ?? '');
		reader.onerror = () => look('');
		reader.readAsDataURL(picked);
	}
	async function bring() {
		busy = true;
		done = !!(await attempt(() => asOwner(t('why_move'), () => call('v1_import', {}))));
		busy = false;
		if (!done) return;
		await app.refresh();
		await pictures();
	}
	/** Old pictures can be large. They are made small one by one, while people already work. */
	let pictureNow = $state('');
	async function pictures() {
		for (let next; (next = await call('v1_next_picture', {}).catch(() => null)); ) {
			pictureNow = t('move_pictures', { done: next.all - next.left + 1, all: next.all });
			const bytes = Uint8Array.from(atob(next.content), (c) => c.charCodeAt(0));
			await call('v1_save_picture', { content: (await small(new Blob([bytes]))) ?? '' });
		}
		pictureNow = '';
		sale.loadPopular(); // somebody may already be selling, and should see them
	}
	/** Things to do something about come before things that are only good to know. */
	const URGENT = ['unfinished', 'damaged', 'unreadable_sale', 'no_price', 'below_zero', 'expired'];
	const notes = $derived([...(found?.notes ?? [])].sort((a, b) => Number(URGENT.includes(b.kind)) - Number(URGENT.includes(a.kind))));
</script>

<Page title={t('move_title')} sideLabel={t('move_title')}>
	{#if !found}
		<p class="max-w-2xl text-lg">{t('move_help')}</p>
		<ol class="flex max-w-2xl list-decimal flex-col gap-2 ps-6">
			<li>{t('move_step_backup')}</li>
			<li>{t('move_step_choose')}</li>
			<li>{t('move_step_check')}</li>
		</ol>
		<input bind:this={file} type="file" accept=".zip" class="sr-only" tabindex="-1" aria-label={t('move_choose')} onchange={chosen} />
		<Button kind="main" class="self-start" disabled={busy} onclick={() => file?.click()}>{busy ? t('move_reading') : t('move_choose')}</Button>
	{:else}
		{#if here && !done}<Note>{t('move_found_here')}</Note>{/if}
		{#if found.vat && !done}<div class="max-w-3xl"><Note tone="warn" title={t('move_vat')}>{t('move_vat_help', { percent: ltr(`${found.vat}%`) })}</Note></div>{/if}
		<dl class="card grid max-w-3xl grid-cols-2 gap-x-6 gap-y-4 p-5 tabular-nums md:grid-cols-4 [&_dd]:text-xl [&_dd]:font-bold [&_dt]:text-muted">
			<div class="col-span-full"><dt>{t('move_shop')}</dt><dd>{found.shop || '–'}</dd></div>
			<div><dt>{t('products')}</dt><dd>{ltr(found.products.toLocaleString('en-US'))}</dd></div>
			{#if found.pictures}<div><dt>{t('pictures')}</dt><dd>{ltr(found.pictures.toLocaleString('en-US'))}</dd></div>{/if}
			<div><dt>{t('move_sales')}</dt><dd>{ltr(found.sales.toLocaleString('en-US'))}</dd></div>
			<div class={found.pictures ? '' : 'md:col-span-2'}><dt>{t('move_total')}</dt><dd>{money(found.sales_total)}</dd></div>
			{#if found.first_at && found.last_at}<div class="col-span-full"><dt>{t('move_period')}</dt><dd class="text-base!">{fullDate(found.first_at)} – {fullDate(found.last_at)}</dd></div>{/if}
		</dl>
		{#if notes.length}
			<h2>{t('move_notes')}</h2>
			<ul class="card max-w-3xl">
				{#each notes as n (n.kind)}
					<li class="flex gap-3 border-b border-line px-4 py-3 last:border-b-0">
						<span class={URGENT.includes(n.kind) ? 'text-warn' : 'text-muted'}><Icon name={URGENT.includes(n.kind) ? 'warn' : 'tick'} /></span>
						<div><b>{t(`move_${n.kind}` as Key, { count: n.count })}</b><br /><span class="text-muted">{t(`move_${n.kind}_help` as Key)}</span>{#if n.names.length}<br />{ltr(n.names.join(', '))}{n.count > n.names.length ? ' …' : ''}{/if}</div>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
	{#snippet side()}
		{#if done && found}
			<Done tag={t('move_done')} label={t('products')} big={ltr(found.products.toLocaleString('en-US'))}>
				{#if pictureNow}<p role="status" class="note bg-soft">{pictureNow}</p>{/if}
				{#if found.vat}<p class="note bg-warn-bg text-warn"><b>{t('move_vat_now')}</b> {t('move_vat_why', { percent: ltr(`${found.vat}%`) })}</p>{/if}
				<p><b>{t('move_count_now')}</b> {t('move_count_why')}</p>
				{#snippet actions()}<Button href="/">{t('go_to_sell')}</Button><Button href="/more/many">{t('many')}</Button><Button kind="main" href="/stock/count">{t('count_stock')}</Button>{/snippet}
			</Done>
		{:else}
			<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
				<h2>{t('move_safe')}</h2>
				<p class="text-muted">{t('move_safe_help')}</p>
				{#if found}<div class="mt-auto flex flex-col gap-2.5"><Button onclick={() => (found = null)}>{t('move_other_file')}</Button><Button kind="main" disabled={busy} onclick={bring}>{busy ? t('move_working') : t('move_bring')}</Button></div>{/if}
			</div>
		{/if}
	{/snippet}
</Page>
