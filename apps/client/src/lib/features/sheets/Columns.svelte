<!-- What each column of the file holds. The person corrects what was not recognised. -->
<script lang="ts">
	import type { SheetRead } from '../../bindings/SheetRead.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Note from '../../ui/Note.svelte';
	import { COLUMNS } from './words.ts';
	let { read = $bindable() }: { read: SheetRead } = $props();

	/** 0 → "A", as in the spreadsheet program. Files are cut after 60 columns. */
	const letter = (i: number) => (i > 25 ? String.fromCharCode(64 + Math.floor(i / 26)) : '') + String.fromCharCode(65 + (i % 26));
	const name = (i: number) => (read.columns[i].heading ? ltr(read.columns[i].heading) : t('sheet_no_heading', { letter: letter(i) }));
	/** One meaning, one column: the newest choice wins. */
	function choose(i: number, field: string) {
		for (const c of read.columns) if (field && c.field === field) c.field = '';
		read.columns[i].field = field;
	}
	const missing = $derived(['name', 'price'].some((f) => read.columns.every((c) => c.field !== f)));
</script>

<section class="flex max-w-3xl flex-col gap-3" aria-labelledby="which">
	<h2 id="which">{t('sheet_which')}</h2>
	<p>{t('sheet_which_help', { row: ltr(read.heading_row) })}</p>
	{#if missing}<Note tone="warn">{t('sheet_need')}</Note>{/if}
	<ul class="card">
		{#each read.columns as c, i (i)}
			{#if c.heading || c.examples.length}
				<li class="flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line px-4 py-3 last:border-b-0">
					<div class="min-w-0 flex-1 basis-52"><b class="break-words">{name(i)}</b><br /><span class="break-words text-muted">{ltr(c.examples.join(' · ') || '–')}</span></div>
					<select class="field basis-60 max-sm:basis-full sm:w-60 {c.field ? 'font-bold' : ''}" aria-label={t('sheet_holds', { name: name(i) })} bind:value={() => c.field, (f) => choose(i, f)}>
						<option value="">{t('sheet_skip')}</option>
						{#each Object.entries(COLUMNS) as [field, text] (field)}<option value={field}>{t(text)}</option>{/each}
					</select>
				</li>
			{/if}
		{/each}
	</ul>
</section>
