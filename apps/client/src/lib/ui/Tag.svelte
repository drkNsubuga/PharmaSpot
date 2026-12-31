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
	<span class="inline-flex items-center gap-1 rounded-full px-2 py-px text-[0.8125rem] font-bold whitespace-nowrap {product.alert === 'expired' ? 'bg-bad-bg text-bad' : 'bg-warn-bg text-warn'}"><Icon name={product.alert === 'expired' ? 'stop' : 'warn'} small />{text}</span>
{/if}
