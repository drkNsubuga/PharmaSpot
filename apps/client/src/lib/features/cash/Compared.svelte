<script lang="ts">
	import type { CashCheck } from '../../bindings/CashCheck.ts';
	import { money } from '../../shop.svelte.ts';
	import { t } from '../../text.svelte.ts';
	import CashLines from './CashLines.svelte';
	/** A counted drawer beside what should be in it. */
	let { check, counted }: { check: CashCheck; counted: number } = $props();
	const gap = $derived(counted - check.expected);
</script>

<dl class="grid grid-cols-2 gap-y-2 tabular-nums [&_dd]:text-end [&_dd]:font-bold [&_dt]:text-muted"><dt>{t('started_with')}</dt><dd>{money(check.float_amount)}</dd><dt>{t('cash_sales')}</dt><dd>{money(check.sales)}</dd><dt>{t('refunds')}</dt><dd>{money(-check.refunds)}</dd>{#if check.cash_in}<dt>{t('money_in')}</dt><dd>{money(check.cash_in)}</dd>{/if}{#if check.cash_out}<dt>{t('money_out')}</dt><dd>{money(-check.cash_out)}</dd>{/if}<dt>{t('should_be')}</dt><dd>{money(check.expected)}</dd><dt>{t('counted')}</dt><dd>{money(counted)}</dd></dl>
<p role="status" class="note font-bold {gap ? 'bg-warn-bg text-warn' : 'bg-good-bg text-good'}">{gap === 0 ? t('exactly_right') : gap < 0 ? t('short_by', { money: money(-gap) }) : t('over_by', { money: money(gap) })}</p>
{#if check.moves.length}<div><h3 class="font-bold">{t('drawer')}</h3><CashLines moves={check.moves} /></div>{/if}
