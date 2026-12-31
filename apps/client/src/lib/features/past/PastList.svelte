<script lang="ts" generics="T extends { at: number }">
	import type { Snippet } from 'svelte';
	import { fullDay } from '../../shop.svelte.ts';
	import { t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import type { Pages } from './pages.svelte.ts';
	type Props = { pages: Pages<T>; label: string; none: string; days?: boolean; row: Snippet<[T]> };
	/** `days`: a heading before the first row of every day. */
	let { pages, label, none, days = false, row }: Props = $props();
	const day = (r: T) => fullDay(r.at);
</script>

{#if pages.rows.length}
	<ul class="card max-w-4xl shrink-0 overflow-hidden" aria-label={label}>
		{#each pages.rows as r, i (i)}
			{#if days && (i === 0 || day(pages.rows[i - 1]) !== day(r))}<li class="border-b border-line bg-bg px-4 py-1.5 text-sm font-semibold text-muted">{day(r)}</li>{/if}
			<li class="border-b border-line last:border-b-0">{@render row(r)}</li>
		{/each}
	</ul>
	{#if pages.next}<div><Button onclick={() => pages.more()}>{t('past_more')}</Button></div>{/if}
{:else if pages.ready}<p class="py-6 text-muted">{none}</p>{/if}
