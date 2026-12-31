<script lang="ts">
	import Icon from './Icon.svelte';
	let { id, text }: { id: string; text: string } = $props();
</script>

<!-- Stands right at the box it is about. Give the box aria-describedby={id}. -->
{#if text}<span {id} class="mt-1 flex items-center gap-1.5 text-sm font-semibold text-bad"><Icon name="stop" small />{text}</span>{/if}
