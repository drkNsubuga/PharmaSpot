<script lang="ts">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { problem } from '../problem.svelte.ts';
	import { t } from '../text.svelte.ts';
	import Note from './Note.svelte';
	type Props = { title: string; sub?: string; hideTitle?: boolean; tools?: Snippet; children: Snippet; side?: Snippet; sideLabel?: string; wide?: boolean; sheet?: boolean };
	/** `sheet`: on a phone the side covers the page when true, and is hidden when false. Leave it out to show it below. */
	const phone = new MediaQuery('(max-width: 759px)', false);
	let { title, sub, hideTitle = false, tools, children, side, sideLabel, wide = false, sheet }: Props = $props();
</script>

<svelte:head><title>{title} · PharmaSpot</title></svelte:head>

<div class="flex min-h-0 flex-1 flex-col overflow-auto md:flex-row md:overflow-hidden">
	<main inert={sheet && phone.current} class="flex min-w-0 flex-1 flex-col gap-3 p-3.5 md:overflow-auto md:p-5">
		<div class="flex flex-wrap items-center gap-2.5 {hideTitle ? 'sr-only' : ''}">
			<h1 class="me-auto">{title} {#if sub}<span class="ms-2 text-base font-normal text-muted">{sub}</span>{/if}</h1>
			{@render tools?.()}
		</div>
		{#if problem.text}
			<Note tone="bad" alert action={t('close')} onaction={() => (problem.text = '')}>{problem.text}</Note>
		{/if}
		{@render children()}
	</main>
	{#if side}
		<aside aria-label={sideLabel ?? title} class="shrink-0 flex-col border-line bg-surface {sheet === false ? 'hidden md:flex' : 'flex'} {sheet ? 'max-md:fixed max-md:inset-0 max-md:z-10 max-md:overflow-auto' : ''} md:overflow-auto md:border-s {wide ? 'md:w-[clamp(21rem,31vw,26rem)]' : 'md:w-[clamp(18rem,26vw,22.5rem)]'}">
			{@render side()}
		</aside>
	{/if}
</div>
