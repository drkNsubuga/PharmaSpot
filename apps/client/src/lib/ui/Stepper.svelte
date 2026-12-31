<script lang="ts">
	import { onDestroy } from 'svelte';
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

	/** Holding a button repeats it. It stops at the limits, so holding − never removes a line. */
	let timer: ReturnType<typeof setTimeout> | undefined;
	let held = false;
	const release = () => clearTimeout(timer);
	function hold(step: number) {
		held = false;
		const again = () => {
			held = true;
			const n = value + step;
			if (n < Math.max(1, min) || n > max) return;
			change(n);
			timer = setTimeout(again, 90);
		};
		clearTimeout(timer);
		timer = setTimeout(again, 450);
	}
	const tap = (e: MouseEvent, step: number) => {
		release();
		// Letting go after holding is not another tap. The keyboard has no detail and never holds.
		if (!held || e.detail === 0) change(value + step);
	};
	onDestroy(release);
</script>

{#snippet round(step: number, sign: string, label: string, off = false)}
	<button type="button" aria-label={label} disabled={off} onpointerdown={() => hold(step)} onpointerup={release} onpointerleave={release} onpointercancel={release} oncontextmenu={(e) => e.preventDefault()} onclick={(e) => tap(e, step)} class="size-11 shrink-0 touch-manipulation rounded-full bg-tint text-xl leading-none font-semibold select-none active:scale-95 disabled:text-muted disabled:opacity-60 motion-reduce:active:scale-100">{sign}</button>
{/snippet}

<div class="inline-flex shrink-0 items-center gap-1">
	{@render round(-1, '−', t('one_less', { name }), value <= min && min === 0)}
	<input aria-label={t('quantity_of', { name })} inputmode="numeric" value={draft ?? value} oninput={(e) => typed(e.currentTarget.value)} onblur={() => (draft = null)} onfocus={(e) => e.currentTarget.select()} class="h-11 w-12 rounded-lg bg-transparent text-center text-[1.0625rem] font-bold" />
	{@render round(1, '+', t('one_more', { name }), value >= max)}
</div>
