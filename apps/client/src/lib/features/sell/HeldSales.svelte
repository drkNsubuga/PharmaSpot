<script lang="ts">
	import type { Held } from '../../bindings/Held.ts';
	import { clockTime, money } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import type { Sale } from './sale.svelte.ts';
	let { sale, list }: { sale: Sale; list: Held[] } = $props();
</script>

<div class="flex items-center justify-between"><h3 class="text-lg font-bold">{t('held_which')}</h3><Button kind="quiet" onclick={() => (sale.choosing = null)}>{t('close')}</Button></div>
<ul class="flex flex-col gap-2 pb-4">
	{#each list as h (h.id)}
		{const name = $derived(h.first ? ltr(h.first) : '–')}
		<li class="flex items-center gap-1 rounded-xl border-[1.5px] border-line ps-1">
			<button type="button" onclick={() => sale.bringBack(h.id)} class="flex min-h-14 min-w-0 flex-1 items-center gap-3 rounded-lg px-3 py-2 text-start hover:bg-soft"><span class="min-w-0 flex-1"><b>{name}</b>{#if h.lines > 1} <span class="text-muted">{t('held_more', { count: ltr(h.lines - 1) })}</span>{/if}<br /><span class="text-muted">{clockTime(h.at)}</span></span><b class="shrink-0 tabular-nums">{money(h.total)}</b></button>
			<Button kind="quiet" aria-label={t('remove_name', { name })} onclick={() => sale.dropHeld(h.id)}>{t('remove')}</Button>
		</li>
	{/each}
</ul>
