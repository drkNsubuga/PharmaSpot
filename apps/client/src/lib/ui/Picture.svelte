<script lang="ts">
	import { picture, wantPicture } from '../picture.svelte.ts';
	type Props = { product: { id: string; picture: number }; name?: string; class?: string };
	/** Give `name` only where the name is not written beside it. */
	let { product, name = '', class: size = '' }: Props = $props();
	$effect(() => wantPicture(product));
	const src = $derived(picture(product));
</script>

{#if src}<img {src} alt={name} class="shrink-0 rounded-lg border border-line bg-white object-contain {size}" />{/if}
