<script lang="ts">
	import type { Snippet } from 'svelte';
	import { isDesktop, openPage } from '../core.ts';
	import { attempt } from '../problem.svelte.ts';
	/** A page about PharmaSpot on the internet. It opens in the browser, never inside the app. */
	let { href, kind = 'plain', children }: { href: string; kind?: 'plain' | 'quiet'; children: Snippet } = $props();
	function open(e: MouseEvent) {
		if (!isDesktop()) return;
		e.preventDefault();
		attempt(() => openPage(href));
	}
</script>

<a {href} target="_blank" rel="noreferrer" onclick={open} class="inline-flex items-center justify-center gap-2 text-center font-semibold {kind === 'plain' ? 'min-h-12 rounded-xl bg-tint px-4' : 'min-h-11 rounded-lg px-1 text-brand underline underline-offset-4'}">{@render children()}</a>
