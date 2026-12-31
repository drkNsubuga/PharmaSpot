<script lang="ts">
	import type { Receipt } from '../../bindings/Receipt.ts';
	import type { Shop } from '../../bindings/Shop.ts';
	import { clockTime, fullDate, money, percent } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { methodName, unitName } from '../../units.ts';
	import { code39 } from './barcode.ts';

	type Props = { r: Receipt; shop: Shop; logo: string; copy?: boolean };
	/** Used on paper and in the preview, so they cannot differ. */
	let { r, shop, logo, copy = false }: Props = $props();
	const style = $derived(shop.receipt);
	/** What fits between the edges of the roll, in millimetres, and a text size that suits it. */
	const [width, points] = $derived({ '58': [48, 8.5], '80': [72, 10], a4: [110, 11] }[style.paper] ?? [72, 10]);
	const size = $derived(points * (style.large_text ? 1.2 : 1));
	/** A star marks the lines with VAT. All lines of a sale have the same rate. */
	const taxed = $derived(r.lines.find((l) => l.vat_rate));
	const bars = $derived(style.barcode ? code39(r.number) : null);
</script>

<div class="bg-white leading-snug text-black tabular-nums [overflow-wrap:anywhere]" style:width="{width}mm" style:max-width="100%" style:font-size="{size}pt">
	{#if logo}<img src={logo} alt="" class="mx-auto mb-2 max-h-[22mm] max-w-[70%] object-contain" />{/if}
	<p dir="auto" class="text-center text-[1.3em] leading-tight font-bold">{shop.name}</p>
	{#if shop.address}<p dir="auto" class="text-center whitespace-pre-line">{shop.address}</p>{/if}
	{#if shop.phone}<p class="text-center">{ltr(shop.phone)}</p>{/if}
	{#if shop.tax_number}<p class="text-center">{ltr(shop.tax_number)}</p>{/if}
	{#if copy}<p class="mt-2 text-center text-[1.3em] font-bold">{t('receipt_copy')}</p>{/if}
	<p class="mt-2 text-center">{ltr(r.number)}<br />{fullDate(r.at)}, {clockTime(r.at)}</p>
	<ul class="my-2 border-y border-dashed border-black py-1">
		{#each r.lines as l (l.id)}
			<li class="flex justify-between gap-2 py-0.5"><span>{ltr(l.name)}{#if l.vat_rate}&nbsp;*{/if}<br />{ltr(`${l.qty} × ${unitName(l.unit)}`)}{#if style.batches && l.batches}<br />{t('batch')} {ltr(l.batches)}{/if}</span><span class="shrink-0">{money(l.qty * l.price)}</span></li>
		{/each}
	</ul>
	{#if r.discount}<p class="flex justify-between"><span>{t('discount')}</span><span>{money(-r.discount)}</span></p>{/if}
	<p class="flex justify-between text-[1.3em] font-bold"><span>{t('total')}</span><span>{money(r.total)}</span></p>
	{#if taxed}
		<p class="flex justify-between gap-2"><span>* {t('vat')} {percent(taxed.vat_rate)}</span><span class="shrink-0">{money(r.vat)}</span></p>
		<p class="mb-1 flex justify-between gap-2"><span>{t('vat_without')}</span><span class="shrink-0">{money(r.total - r.vat)}</span></p>
	{/if}
	{#each r.paid as p (p.method)}
		<p class="flex justify-between gap-2"><span>{methodName(p.method)}</span><span class="shrink-0">{money(p.given)}</span></p>
		{#if p.reference}<p class="flex flex-wrap justify-between gap-x-2"><span>{t('transaction_id')}</span><span class="ms-auto max-w-full text-end [overflow-wrap:anywhere]">{ltr(p.reference)}</span></p>{/if}
	{/each}
	{#if r.change}<p class="flex justify-between"><span>{t('change')}</span><span>{money(r.change)}</span></p>{/if}
	{#if r.refunded}<p class="font-bold">{t('refunded', { money: money(r.refunded) })}</p>{/if}
	{#if r.refunded_vat}<p class="flex justify-between gap-2"><span>{t('vat_refunded')}</span><span class="shrink-0">{money(r.refunded_vat)}</span></p>{/if}
	{#if shop.footer}<p dir="auto" class="mt-2 text-center whitespace-pre-line">{shop.footer}</p>{/if}
	{#if bars}<svg viewBox="0 0 {bars.width} 1" preserveAspectRatio="none" role="img" aria-label={t('barcode_of', { number: ltr(r.number) })} class="mx-auto mt-3 block h-[9mm] w-[92%]"><path d={bars.path} /></svg>{/if}
</div>
