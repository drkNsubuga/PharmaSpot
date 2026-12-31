<script lang="ts">
	import type { CashMove } from '../../bindings/CashMove.ts';
	import { clockTime, money } from '../../shop.svelte.ts';
	import { ltr, t, type Key } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	/** `undo` is left out where people only read. */
	let { moves, undo }: { moves: CashMove[]; undo?: (id: string) => void } = $props();
</script>

<ul class="flex flex-col">
	{#each moves as m (m.id)}
		<li class="flex flex-wrap items-center gap-x-3 border-b border-line py-2.5">
			<span class="min-w-0 flex-1 basis-32"><b class={m.undone ? 'text-muted line-through' : ''}>{t(`cash_${m.kind}` as Key)}</b>{#if m.undone}<span class="ms-2 text-muted">{t('undone')}</span>{/if}<br /><span class="text-muted">{[clockTime(m.at), m.note && ltr(m.note)].filter(Boolean).join(' · ')}</span></span>
			<b class="tabular-nums {m.undone ? 'text-muted line-through' : ''}">{money(m.amount)}</b>
			{#if undo && !m.undone}<Button kind="quiet" onclick={() => undo(m.id)} aria-label="{t('undo')}: {t(`cash_${m.kind}` as Key)} {money(m.amount)}">{t('undo')}</Button>{/if}
		</li>
	{/each}
</ul>
