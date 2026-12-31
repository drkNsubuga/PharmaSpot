<script lang="ts">
	import type { Product } from '../../bindings/Product.ts';
	import { money, month } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import { formName, unitLow } from '../../units.ts';
	import Picture from '../../ui/Picture.svelte';
	import Tag from '../../ui/Tag.svelte';
	import { fullName, type Sale } from './sale.svelte.ts';
	let { sale }: { sale: Sale } = $props();
	const shown = $derived(sale.query ? [] : sale.popular);
	let list = $state<HTMLElement>();
	$effect(() => list?.children[sale.selected]?.scrollIntoView({ block: 'nearest' }));
	/** The strip, if there is one: the usual thing to sell. */
	const usual = (p: Product) => p.units[Math.min(1, p.units.length - 1)];
</script>

<div class="min-h-60 flex-1 overflow-auto p-0.5">
{#if shown.length}
	<h2 id="popular" class="mb-1.5 text-base">{t('sold_most')}</h2>
	<ul aria-labelledby="popular" class="mb-4 grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] gap-2">
		{#each shown as p (p.id)}
			<li class="flex"><button type="button" onclick={() => sale.add(p)} class="card flex min-h-24 w-full flex-col items-start gap-0.5 rounded-xl px-3 py-2.5 text-start leading-tight hover:border-brand active:scale-[0.98] motion-reduce:active:scale-100"><b>{ltr(p.name)}<br />{ltr(p.strength)}</b><span class="text-sm text-muted">{formName(p.form)}</span><Tag product={p} /><span class="mt-auto flex w-full items-end justify-between gap-2 pt-1"><b class="tabular-nums">{money(usual(p).price)}</b><Picture product={p} class="h-14 w-[4.5rem]" /></span></button></li>
		{/each}
	</ul>
	<h2 class="mb-1.5 text-base">{t('all_products')}</h2>
{/if}

<ul bind:this={list} class="card overflow-hidden" aria-label={t('products')}>
	{#each sale.results as p, i (p.id)}
		{const unit = $derived(usual(p))}
		<li>
			<button type="button" onclick={() => sale.add(p)} aria-current={i === sale.selected ? 'true' : undefined} class="flex min-h-15 w-full items-center gap-4 border-b border-line px-4 py-2 text-start hover:bg-soft {i === sale.selected ? 'bg-soft shadow-[inset_0.25rem_0_0_var(--brand)] rtl:shadow-[inset_-0.25rem_0_0_var(--brand)]' : ''}">
				<span class="min-w-0 flex-1">
					<span class="flex flex-wrap items-center gap-x-2 gap-y-0.5"><b class="text-[1.0625rem]">{fullName(p)}</b> {formName(p.form)} <Tag product={p} /></span>
					<span class="block text-sm text-muted">
						{#if p.brand}{ltr(p.brand)} ·{/if}
						{#if p.batch}{t('batch')} {ltr(p.batch)} · {t('expires')} {month(p.expires)} ·{/if}
						{t('shelf')} {ltr(p.shelf || '–')}
					</span>
				</span>
				<span class="shrink-0 text-end tabular-nums"><b>{money(unit.price)}</b><span class="block text-sm text-muted">{t('per_unit_left', { unit: unitLow(unit.name), left: Math.floor(p.stock / unit.size) })}</span></span>
			</button>
		</li>
	{:else}
		<li class="px-6 py-10 text-center"><b>{sale.query ? t('none_match', { query: sale.query }) : t('no_products')}</b><br />{sale.query ? t('none_match_help') : t('no_products_help')}</li>
	{/each}
</ul>
</div>
