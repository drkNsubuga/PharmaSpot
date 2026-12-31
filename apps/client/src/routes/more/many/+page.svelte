<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import Shelves from '#lib/features/stock/Shelves.svelte';
	import Strengths from '#lib/features/stock/Strengths.svelte';
	import { ownerDid } from '#lib/owner.svelte.ts';
	import { t } from '#lib/text.svelte.ts';
	import Chips from '#lib/ui/Chips.svelte';
	import Page from '#lib/ui/Page.svelte';

	let open = $state(false);
	let what = $state<'shelf' | 'strength'>('shelf');
	onMount(async () => {
		open = await ownerDid(t('why_many'));
		if (!open) goto('/more');
	});
</script>

<Page title={t('many')}>
	{#if open}
		<Chips label={t('many_what')} options={[['shelf', t('shelf')], ['strength', t('strength')]]} bind:value={what} />
		{#if what === 'shelf'}<Shelves />{:else}<Strengths />{/if}
	{/if}
</Page>
