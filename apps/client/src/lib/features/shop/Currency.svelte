<script lang="ts">
	import { CURRENCIES, CURRENCY_OF, decimalsOf } from '../../currency.ts';
	import { countries, currencies } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { locale } from '../../text.svelte.ts';
	import { zoneFor, zonesOf } from '../../zone.ts';
	import Chips from '../../ui/Chips.svelte';
	/** `zone` is only asked for in Settings. At the first start it follows the country. */
	type Props = { country: string; currency: string; decimals: number; zone?: string };
	let { country = $bindable(), currency = $bindable(), decimals = $bindable(), zone = $bindable() }: Props = $props();
	const [lands, codes] = [countries(), currencies()];

	/** The country chooses its currency, and the currency its smallest amount. Each can still be changed. */
	function pay(code: string) {
		[currency, decimals] = [code, decimalsOf(code)];
	}
	function live(land: string) {
		country = land;
		if (zone) zone = zoneFor(land, zone);
		if (CURRENCY_OF[land]) pay(CURRENCY_OF[land]);
	}
	const zones = $derived(zone ? [...new Set([zone, ...zonesOf(country)])].sort() : []);
	const there = $derived(new Date().toLocaleTimeString(locale(), { hour: '2-digit', minute: '2-digit', timeZone: zone }));
</script>

<div class="flex flex-wrap items-end gap-3">
	<label class="flex grow basis-52 flex-col gap-1"><span class="text-sm font-semibold">{t('country')}</span>
		<select class="field" bind:value={() => country, live}>
			{#if !CURRENCY_OF[country]}<option value={country}>{t('another_country')}</option>{/if}
			{#each lands as [code, name] (code)}<option value={code}>{name}</option>{/each}
		</select>
	</label>
	<label class="flex grow basis-52 flex-col gap-1"><span class="text-sm font-semibold">{t('currency')}</span>
		<select class="field" bind:value={() => currency, pay}>
			{#if !CURRENCIES.includes(currency)}<option value={currency}>{currency}</option>{/if}
			{#each codes as [code, name] (code)}<option value={code}>{name}</option>{/each}
		</select>
	</label>
	<div class="flex flex-col gap-1"><span class="text-sm font-semibold">{t('smallest_amount')}</span><Chips label={t('smallest_amount')} options={[[0, ltr('1')], [2, ltr('0.01')], [3, ltr('0.001')]]} bind:value={decimals} /></div>
	{#if zone}
		<label class="flex grow basis-52 flex-col gap-1"><span class="text-sm font-semibold">{t('time_zone')}</span>
			<select class="field" bind:value={zone} aria-describedby="zone-now">{#each zones as z (z)}<option value={z}>{z.replaceAll('_', ' ')}</option>{/each}</select>
		</label>
		<p id="zone-now" class="flex min-h-11 items-center text-muted">{t('time_zone_now', { time: there })}</p>
	{/if}
</div>
