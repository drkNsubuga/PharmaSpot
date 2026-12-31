<!-- What would come in, what stays out and why, and the first products as PharmaSpot understood them. -->
<script lang="ts">
	import type { SheetCheck } from '../../bindings/SheetCheck.ts';
	import type { SheetProblem } from '../../bindings/SheetProblem.ts';
	import { money, month } from '../../shop.svelte.ts';
	import { ltr, t, type Key } from '../../text.svelte.ts';
	import Icon from '../../ui/Icon.svelte';
	import { unitLow, unitName } from '../../units.ts';
	import { packs } from '../stock/packs.ts';
	let { check }: { check: SheetCheck } = $props();

	const PACK = ['price_needed', 'size_needed', 'size_wrong'];
	const reason = (p: SheetProblem) => t(`sheet_bad_${p.code}` as Key, { about: PACK.includes(p.code) ? unitLow(p.about) : ltr(p.about) });
	const rows = $derived(Object.entries(Object.groupBy(check.problems, (p) => p.row)) as [string, SheetProblem[]][]);
	const URGENT = ['expired', 'no_expiry', 'left_out'];
	const notes = $derived([...check.notes].sort((a, b) => Number(URGENT.includes(b.kind)) - Number(URGENT.includes(a.kind))));
	const number = (n: number) => ltr(n.toLocaleString('en-US'));
</script>

<!-- `count` chooses the plural and is also shown, so it stays a plain number. -->
<dl class="card grid max-w-3xl gap-x-6 gap-y-4 p-5 md:grid-cols-3 [&_dt]:text-lg [&_dt]:font-bold">
	<div class="text-good"><dt class="flex gap-2"><Icon name="tick" />{t('sheet_new', { count: check.products })}</dt>{#if check.products}<dd>{check.batches ? t('sheet_new_help', { count: check.batches }) : t('sheet_new_empty')}</dd>{/if}</div>
	{#if check.there}<div><dt>{t('sheet_there', { count: check.there })}</dt><dd class="text-muted">{t('sheet_there_help')}</dd></div>{/if}
	{#if check.problem_rows}<div class="text-warn"><dt class="flex gap-2"><Icon name="warn" />{t('sheet_out_rows', { count: check.problem_rows })}</dt><dd>{t('sheet_out_rows_help')}</dd></div>{/if}
</dl>

{#if check.problem_rows}
	<section class="flex max-w-3xl flex-col gap-2.5" aria-labelledby="stay-out">
		<h2 id="stay-out">{t('sheet_out_rows', { count: check.problem_rows })}</h2>
		<ul class="card max-h-96 overflow-auto" aria-labelledby="stay-out">
			{#each rows as [row, list] (row)}
				<li class="flex flex-wrap gap-x-4 border-b border-line px-4 py-2.5 last:border-b-0"><b class="w-20 shrink-0">{t('sheet_row', { row: ltr(row) })}</b><div class="min-w-0 flex-1 basis-52">{#if list[0].name}<b class="break-words">{ltr(list[0].name)}</b><br />{/if}{#each list as p, i (i)}<span class="block break-words">{reason(p)}</span>{/each}</div></li>
			{/each}
			{#if check.problem_rows > rows.length}<li class="px-4 py-2.5 text-muted">{t('and_more', { count: check.problem_rows - rows.length })}</li>{/if}
		</ul>
	</section>
{/if}

{#if notes.length}
	<h2>{t('move_notes')}</h2>
	<ul class="card max-w-3xl">
		{#each notes as n (n.kind)}
			<li class="flex gap-3 border-b border-line px-4 py-3 last:border-b-0">
				<span class={URGENT.includes(n.kind) ? 'text-warn' : 'text-muted'}><Icon name={URGENT.includes(n.kind) ? 'warn' : 'tick'} /></span>
				<div class="min-w-0"><b>{t(`sheet_${n.kind}` as Key, { count: n.count })}</b><br /><span class="text-muted">{t(`sheet_${n.kind}_help` as Key)}</span><br /><span class="break-words">{ltr(n.names.join(', '))}{n.count > n.names.length ? ' …' : ''}</span></div>
			</li>
		{/each}
	</ul>
{/if}

{#if check.first.length}
	<section class="flex max-w-3xl flex-col gap-2.5" aria-labelledby="first">
		<h2 id="first">{t('sheet_first')}</h2>
		<p>{t('sheet_first_help')}</p>
		<ul class="card" aria-labelledby="first">
			{#each check.first as p (p.row)}
				<li class="flex flex-col gap-0.5 border-b border-line px-4 py-3 last:border-b-0">
					<b class="break-words">{ltr(p.name)}</b>
					<span class="flex flex-wrap gap-x-4">{#each p.units as u (u.size)}<span>{unitName(u.name)}{#if u.size > 1}&nbsp;({number(u.size)}){/if}: <b>{money(u.price)}</b></span>{/each}{#if p.vat}<span>{t('vat_yes')}</span>{/if}</span>
					{#each p.batches as b, i (i)}<span class="text-muted">{packs(p, b.qty)}{#if b.code}, {t('batch')} {ltr(b.code)}{/if}{#if b.expires}, {t('sheet_expires')} {month(b.expires)}{/if}{#if b.cost}, {t('sheet_f_cost')} {money(b.cost)} / {number(b.cost_size)} × {unitLow(p.units[0].name)}{/if}</span>{/each}
					{#if p.barcodes.length}<span class="break-words text-muted">{t('show_barcode')}: {ltr(p.barcodes.join(', '))}</span>{/if}
				</li>
			{/each}
			{#if check.products > check.first.length}<li class="px-4 py-2.5 text-muted">{t('and_more', { count: check.products - check.first.length })}</li>{/if}
		</ul>
	</section>
{/if}
