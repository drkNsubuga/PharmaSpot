<script lang="ts">
	import { app, parseMoney, tidyMoney } from '../shop.svelte.ts';
	import { ltr } from '../text.svelte.ts';
	type Props = { value: string; label?: string; disabled?: boolean; big?: boolean; input?: HTMLInputElement; class?: string };
	let { value = $bindable(), label, disabled, big = false, input = $bindable(), class: more = '' }: Props = $props();

	const wrong = $derived(value !== '' && parseMoney(value) === null);

	/** Puts commas in while typing, and keeps the cursor after the same digit. */
	function typed(e: Event & { currentTarget: HTMLInputElement }) {
		const box = e.currentTarget;
		const digits = (s: string) => s.replace(/[^\d.]/g, '').length;
		const after = digits(box.value.slice(box.selectionStart ?? box.value.length));
		value = box.value = tidyMoney(box.value);
		let at = value.length;
		while (at > 0 && digits(value.slice(at)) < after) at--;
		box.setSelectionRange(at, at);
	}
</script>

<span class="field-box {big ? 'h-12!' : ''} {wrong ? 'border-2! border-bad!' : ''} {more}">
	<span class="text-muted">{ltr(app.shop?.currency ?? '')}</span>
	<input bind:this={input} {value} oninput={typed} aria-label={label} aria-invalid={wrong} {disabled} inputmode="decimal" autocomplete="off" class="font-bold tabular-nums {big ? 'text-xl' : ''}" />
</span>
