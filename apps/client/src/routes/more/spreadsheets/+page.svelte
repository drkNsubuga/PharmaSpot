<script lang="ts">
	import { call } from '#lib/core.ts';
	import type { SheetCheck } from '#lib/bindings/SheetCheck.ts';
	import type { SheetRead } from '#lib/bindings/SheetRead.ts';
	import Columns from '#lib/features/sheets/Columns.svelte';
	import Preview from '#lib/features/sheets/Preview.svelte';
	import TakeOut from '#lib/features/sheets/TakeOut.svelte';
	import { known } from '#lib/features/sheets/words.ts';
	import { asOwner } from '#lib/owner.svelte.ts';
	import { attempt, problem } from '#lib/problem.svelte.ts';
	import { app } from '#lib/shop.svelte.ts';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Done from '#lib/ui/Done.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';

	let read = $state<SheetRead | null>(null);
	/** What would come in. Null while somebody looks at the columns. */
	let check = $state<SheetCheck | null>(null);
	let done = $state<SheetCheck | null>(null);
	let busy = $state(false);
	let file = $state<HTMLInputElement>();
	let out = $state<TakeOut>();

	const asked = <T,>(act: () => Promise<T>) => attempt(() => asOwner(t('why_sheet_in'), act));

	async function chosen(e: Event & { currentTarget: HTMLInputElement }) {
		const picked = e.currentTarget.files?.[0];
		if (!picked) return;
		busy = true;
		[read, check, done] = [null, null, null];
		if (picked.size > 10 * 1024 * 1024) problem.text = t('error_sheet_too_large');
		else await open(await text(picked));
		if (file) file.value = ''; // the same file again, after somebody corrected it
		busy = false;
	}
	const text = (picked: File) =>
		new Promise<string>((done) => {
			const reader = new FileReader();
			reader.onload = () => done(String(reader.result).split(',')[1] ?? '');
			reader.onerror = () => done('!');
			reader.readAsDataURL(picked);
		});
	async function open(content: string) {
		read = await asked(() => call('sheet_read', { file: content, words: known() }));
		// Our own template, or a file with clear names: nothing to ask.
		if (read?.columns.every((c) => c.field || !(c.heading || c.examples.length))) await look();
	}
	async function look() {
		if (!read || !needed) return;
		busy = true;
		const columns = read.columns.map((c) => c.field);
		check = await asked(() => call('sheet_check', { columns }));
		busy = false;
	}
	async function bring() {
		busy = true;
		done = await asked(() => call('sheet_import', {}));
		if (done) await app.refresh();
		busy = false;
	}
	const needed = $derived(['name', 'price'].every((f) => read?.columns.some((c) => c.field === f)));
</script>

<Page title={t('sheets')} side={read ? side : undefined} sideLabel={t('sheet_in')}>
	{#if done}
		<Preview check={{ ...done, first: [] }} />
	{:else if check}
		<Preview {check} />
	{:else if read}
		<Columns bind:read />
	{:else}
		<section class="card flex max-w-3xl flex-col items-start gap-3 p-5" aria-labelledby="in">
			<h2 id="in">{t('sheet_in')}</h2>
			<p>{t('sheet_in_help')}</p>
			<Button kind="main" disabled={busy} onclick={() => file?.click()}>{busy ? t('move_reading') : t('sheet_choose')}</Button>
			<p class="mt-2">{t('sheet_template_help')}</p>
			<Button disabled={busy} onclick={() => out?.save('template')}>{t('sheet_template')}</Button>
		</section>
		<TakeOut bind:this={out} />
	{/if}
	<input bind:this={file} type="file" accept=".xlsx,.csv" class="sr-only" tabindex="-1" aria-label={t('sheet_choose')} onchange={chosen} />
</Page>

{#snippet side()}
	{#if done}
		<Done tag={t('sheet_done')} label={t('products')} big={ltr(done.products.toLocaleString('en-US'))}>
			<p>{t('sheet_done_help')}</p>
			{#snippet actions()}<Button href="/more/backup">{t('backups')}</Button><Button onclick={() => (read = check = done = null)}>{t('move_other_file')}</Button><Button kind="main" href="/stock">{t('back_to_stock')}</Button>{/snippet}
		</Done>
	{:else}
		<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
			<h2>{t('sheet_safe')}</h2>
			<p class="text-muted">{t('sheet_safe_help')}</p>
			{#if check && !check.products}<Note>{t('sheet_nothing')}</Note>{/if}
			<div class="mt-auto flex flex-col gap-2.5">
				<Button disabled={busy} onclick={() => file?.click()}>{t('move_other_file')}</Button>
				{#if check}
					<Button disabled={busy} onclick={() => (check = null)}>{t('sheet_columns_again')}</Button>
					<Button kind="main" disabled={busy || !check.products} onclick={bring}>{busy ? t('sheet_bringing') : t('sheet_bring', { count: check.products })}</Button>
				{:else}<Button kind="main" disabled={busy || !needed} onclick={look}>{t('sheet_look')}</Button>{/if}
			</div>
		</div>
	{/if}
{/snippet}
