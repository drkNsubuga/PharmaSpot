<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	/** `...rest` also reaches links, for their labels. */
	type Props = HTMLButtonAttributes & { kind?: 'main' | 'plain' | 'quiet'; href?: string; children: Snippet };
	let { kind = 'plain', href, children, class: more = '', ...rest }: Props = $props();
	/** One main button per screen. Buttons are filled; only things you type in have an outline. */
	const looks = {
		main: 'min-h-14 rounded-[0.875rem] bg-fill px-5 text-lg font-bold text-white disabled:bg-line disabled:text-muted',
		plain: 'min-h-12 rounded-xl bg-tint px-4 font-semibold disabled:text-muted disabled:opacity-60',
		quiet: 'min-h-11 rounded-lg px-3 font-semibold text-brand'
	};
	const look = $derived(`inline-flex items-center justify-center gap-2 text-center active:scale-[0.98] motion-reduce:active:scale-100 ${looks[kind]} ${more}`);
</script>

{#if href}
	<a {href} class={look} aria-label={rest['aria-label']}>{@render children()}</a>
{:else}
	<button type="button" class={look} {...rest}>{@render children()}</button>
{/if}
