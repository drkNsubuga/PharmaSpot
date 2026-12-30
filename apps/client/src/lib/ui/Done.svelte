<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';
	type Props = { tag: string; label?: string; big: string; children?: Snippet; actions: Snippet };
	let { tag, label, big, children, actions }: Props = $props();
</script>

<div class="flex flex-1 flex-col gap-4 p-5 md:p-6">
	<div role="status" class="flex flex-col gap-1.5 rounded-[1.25rem] bg-good-bg px-6 py-6 text-good">
		<span class="flex items-center gap-2.5 font-bold"><Icon name="tick" />{tag}</span>
		{#if label}<span class="mt-3 text-lg">{label}</span>{/if}
		<strong class="text-[2.5rem] leading-[1.1] tracking-tight tabular-nums">{big}</strong>
	</div>
	{@render children?.()}
	<div class="mt-auto flex flex-col gap-2.5 pt-4">{@render actions()}</div>
</div>
