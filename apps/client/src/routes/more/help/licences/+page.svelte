<script lang="ts">
	import { onMount } from 'svelte';
	import { ltr, t } from '#lib/text.svelte.ts';
	import Page from '#lib/ui/Page.svelte';

	/** Made by scripts/licences.mjs at every build. The first one is ours. */
	interface Licence { names: string[]; licence: string; text: string }
	let list = $state.raw<Licence[]>([]);
	let open = $state(-1);
	onMount(async () => (list = await (await fetch('/licences.json')).json()));
</script>

<Page title={t('licences')}>
	<p class="max-w-3xl text-muted">{t('licences_help')}</p>
	<div class="card max-w-5xl divide-y divide-line">
		{#each list as l, i (i)}
			<div>
				<button type="button" aria-expanded={open === i} onclick={() => (open = open === i ? -1 : i)} class="flex min-h-13 w-full items-center gap-4 px-5 py-3 text-start"><span class="line-clamp-2 min-w-0 flex-1 {i ? '' : 'font-bold'}">{ltr(l.names.join(', '))}</span><span class="shrink-0 text-muted">{ltr(l.licence)}</span></button>
				{#if open === i}<div dir="ltr" lang="en" class="px-5 pb-5 text-sm"><p class="mb-3 text-muted">{l.names.join(', ')}</p><div class="whitespace-pre-wrap select-text">{l.text}</div></div>{/if}
			</div>
		{/each}
	</div>
</Page>
