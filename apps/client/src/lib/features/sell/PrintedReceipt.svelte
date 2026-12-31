<script lang="ts">
	import { app, clockTime, fullDate, money } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { paper } from './print.svelte.ts';
	const r = $derived(paper.receipt);
</script>

{#if r}
	<!-- Fits 58 mm and 80 mm rolls: the printer's paper size decides the width. -->
	<section class="paper hidden bg-white text-[10pt] leading-snug text-black tabular-nums print:block" aria-label={t('receipt')}>
		<p class="text-center text-[13pt] font-bold">{app.shop?.name}</p>
		{#if app.shop?.phone}<p class="text-center">{ltr(app.shop.phone)}</p>{/if}
		<p class="mt-2 text-center">{ltr(r.number)}<br />{fullDate(r.at)}, {clockTime(r.at)}</p>
		<ul class="my-2 border-y border-dashed border-black py-1">
			{#each r.lines as l (l.id)}<li class="flex justify-between gap-2 py-0.5"><span>{ltr(l.name)}<br />{ltr(`${l.qty} × ${l.unit}`)}</span><span class="shrink-0">{money(l.qty * l.price)}</span></li>{/each}
		</ul>
		{#if r.discount}<p class="flex justify-between"><span>{t('discount')}</span><span>{money(-r.discount)}</span></p>{/if}
		<p class="flex justify-between text-[13pt] font-bold"><span>{t('total')}</span><span>{money(r.total)}</span></p>
		<p class="flex justify-between"><span>{t(r.method === 'cash' ? 'cash' : r.method === 'mobile' ? 'mobile_money' : 'card')}</span><span>{money(r.given)}</span></p>
		{#if r.change}<p class="flex justify-between"><span>{t('change')}</span><span>{money(r.change)}</span></p>{/if}
		{#if r.refunded}<p class="font-bold">{t('refunded', { money: money(r.refunded) })}</p>{/if}
		{#if app.shop?.footer}<p class="mt-2 text-center">{app.shop.footer}</p>{/if}
	</section>
{/if}
