<script lang="ts">
	import { app } from '../../shop.svelte.ts';
	import { t } from '../../text.svelte.ts';
	import { paper } from './print.svelte.ts';
	import ReceiptPaper from './ReceiptPaper.svelte';
	const shop = $derived(paper.shop ?? app.shop);
</script>

{#if paper.receipt && shop}
	<section class="paper hidden bg-white print:block" aria-label={t('receipt')}>
		{#each { length: shop.receipt.copies }, i (i)}<div class={i ? 'break-before-page' : ''}><ReceiptPaper r={paper.receipt} {shop} logo={paper.logo} copy={paper.copy} /></div>{/each}
	</section>
{/if}
