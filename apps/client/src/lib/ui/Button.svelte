<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	type Props = HTMLButtonAttributes & { kind?: 'main' | 'plain' | 'quiet'; href?: string; children: Snippet };
	let { kind = 'plain', href, children, class: more = '', ...rest }: Props = $props();
	/** One main button per screen. */
	const looks = {
		main: 'min-h-14 rounded-[0.875rem] bg-brand px-5 text-lg font-bold text-on-brand disabled:bg-line disabled:text-muted',
		plain: 'min-h-12 rounded-xl border-[1.5px] border-edge px-4 font-semibold disabled:border-line disabled:text-muted',
		quiet: 'min-h-11 rounded-lg px-3 font-semibold text-brand'
	};
	const look = $derived(`inline-flex items-center justify-center gap-2 text-center ${looks[kind]} ${more}`);
</script>

{#if href}
	<a {href} class={look}>{@render children()}</a>
{:else}
	<button type="button" class={look} {...rest}>{@render children()}</button>
{/if}
