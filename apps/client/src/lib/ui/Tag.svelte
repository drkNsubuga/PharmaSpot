<script lang="ts">
	import type { Product } from '../bindings/Product.ts';
	import { expiresIn, t } from '../text.svelte.ts';
	import Icon from './Icon.svelte';
	let { product }: { product: Product } = $props();
	const text = $derived(
		{
			soon: expiresIn(product.months_left ?? 0),
			low: t('alert_low'),
			zero: t('alert_zero'),
			recount: t('alert_recount'),
			expired: t('alert_expired')
		}[product.alert]
	);
</script>

{#if text}
	<span class="inline-flex max-w-full items-center gap-1 rounded-xl px-2 py-px text-[0.8125rem] font-bold {product.alert === 'expired' ? 'bg-bad-bg text-bad' : 'bg-warn-bg text-warn'}"><Icon name={product.alert === 'expired' ? 'stop' : 'warn'} small />{text}</span>
{/if}
