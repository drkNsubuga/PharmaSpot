<script lang="ts">
	import type { Product } from '../bindings/Product.ts';
	import { t } from '../text.svelte.ts';
	let { product }: { product: Product } = $props();
	const text = $derived(
		{
			soon: product.months_left ? t('alert_soon', { count: product.months_left }) : t('alert_soon_zero'),
			low: t('alert_low'),
			zero: t('alert_zero'),
			recount: t('alert_recount'),
			expired: t('alert_expired')
		}[product.alert]
	);
</script>

{#if text}
	<span class="rounded-full px-2.5 py-px text-[0.8125rem] font-bold whitespace-nowrap {product.alert === 'expired' ? 'bg-bad-bg text-bad' : 'bg-warn-bg text-warn'}">{text}</span>
{/if}
