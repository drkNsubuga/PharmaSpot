<script lang="ts">
	import { money, month } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Tag from '../../ui/Tag.svelte';
	import { fullName, type Sale } from './sale.svelte.ts';
	let { sale }: { sale: Sale } = $props();
</script>

<ul class="card min-h-60 flex-1 overflow-auto" aria-label={t('products')}>
	{#each sale.results as p, i (p.id)}
		{const unit = $derived(p.units[Math.min(1, p.units.length - 1)])}
		<li>
			<button type="button" onclick={() => sale.add(p)} aria-current={i === sale.selected ? 'true' : undefined} class="flex min-h-15 w-full items-center gap-4 border-b border-line px-4 py-2 text-start hover:bg-soft {i === sale.selected ? 'bg-soft shadow-[inset_0.25rem_0_0_var(--brand)] rtl:shadow-[inset_-0.25rem_0_0_var(--brand)]' : ''}">
				<span class="min-w-0 flex-1">
					<span class="flex flex-wrap items-center gap-x-2 gap-y-0.5"><b class="text-[1.0625rem]">{fullName(p)}</b> {p.form} <Tag product={p} /></span>
					<span class="block text-sm text-muted">
						{#if p.brand}{ltr(p.brand)} ·{/if}
						{#if p.batch}{t('batch')} {ltr(p.batch)} · {t('expires')} {month(p.expires)} ·{/if}
						{t('shelf')} {ltr(p.shelf || '–')}
					</span>
				</span>
				<span class="shrink-0 text-end tabular-nums"><b>{money(unit.price)}</b><span class="block text-sm text-muted">{t('per_unit_left', { unit: unit.name.toLowerCase(), left: Math.floor(p.stock / unit.size) })}</span></span>
			</button>
		</li>
	{:else}
		<li class="px-6 py-10 text-center"><b>{sale.query ? t('none_match', { query: sale.query }) : t('no_products')}</b><br />{sale.query ? t('none_match_help') : t('no_products_help')}</li>
	{/each}
</ul>
