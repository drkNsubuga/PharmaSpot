<script lang="ts">
	import { COUNTRIES, countries } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Chips from '../../ui/Chips.svelte';
	type Props = { country: string; currency: string; decimals: number };
	let { country = $bindable(), currency = $bindable(), decimals = $bindable() }: Props = $props();
	const list = countries();
</script>

<div class="flex flex-wrap items-end gap-3">
	<label class="flex grow basis-52 flex-col gap-1"><span class="text-sm font-semibold">{t('country')}</span>
		<select class="field" bind:value={() => country, (c) => { country = c; [currency, decimals] = COUNTRIES[c] ?? [currency, decimals]; }}>
			{#if !COUNTRIES[country]}<option value={country}>{t('another_country')}</option>{/if}
			{#each list as [code, name] (code)}<option value={code}>{name}</option>{/each}
		</select>
	</label>
	<label class="flex w-32 flex-col gap-1"><span class="text-sm font-semibold">{t('currency_sign')}</span><input class="field" maxlength="6" bind:value={currency} /></label>
	<div class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('smallest_amount')}</span><Chips label={t('smallest_amount')} options={[[0, ltr('1')], [2, ltr('0.01')], [3, ltr('0.001')]]} bind:value={decimals} /></div>
</div>
