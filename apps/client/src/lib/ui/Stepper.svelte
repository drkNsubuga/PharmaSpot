<script lang="ts">
	import { t } from '../text.svelte.ts';
	type Props = { value: number; name: string; min?: number; max?: number; change: (n: number) => void };
	let { value, name, min = 1, max = 99999, change }: Props = $props();
	/** While someone is typing, an empty box is fine. The number changes only when it is valid. */
	let draft = $state<string | null>(null);
	const typed = (text: string) => {
		draft = text.replace(/\D/g, '').slice(0, 5);
		const n = Number(draft);
		if (draft && n >= min && n <= max) change(n);
	};
</script>

<div class="flex shrink-0 items-center rounded-xl border-[1.5px] border-edge">
	<button type="button" aria-label={t('one_less', { name })} onclick={() => change(value - 1)} class="h-[2.6rem] w-11 text-xl">−</button>
	<input aria-label={t('quantity_of', { name })} inputmode="numeric" value={draft ?? value} oninput={(e) => typed(e.currentTarget.value)} onblur={() => (draft = null)} onfocus={(e) => e.currentTarget.select()} class="h-[2.6rem] w-11 bg-transparent text-center font-bold" />
	<button type="button" aria-label={t('one_more', { name })} disabled={value >= max} onclick={() => change(value + 1)} class="h-[2.6rem] w-11 text-xl disabled:text-muted">+</button>
</div>
