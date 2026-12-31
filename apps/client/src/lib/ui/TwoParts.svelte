<!-- Two amounts that are together exactly `total`. The person types one, and the other follows. -->
<script lang="ts">
	import { amount, parseMoney } from '../shop.svelte.ts';
	import FieldError from './FieldError.svelte';
	import MoneyField from './MoneyField.svelte';
	type Props = {
		total: number;
		names: string[];
		/** The largest amount of each. */
		most: number[];
		/** A note below each box. */
		notes?: string[];
		/** Null: nothing is typed yet, or it is not possible. */
		parts: number[] | null;
		/** What to say when it is not possible. */
		wrong: string;
		input?: HTMLInputElement;
	};
	let { total, names, most, notes = [], parts = $bindable(), wrong, input = $bindable() }: Props = $props();
	const id = $props.id();

	let typed = $state<{ at: number; text: string } | null>(null);
	const shown = (at: number) => (typed?.at === at ? typed.text : parts ? amount(parts[at]) : '');
	function type(at: number, text: string) {
		typed = { at, text };
		const n = parseMoney(text) ?? -1;
		const both = at ? [total - n, n] : [n, total - n];
		parts = both.every((part, i) => part >= 0 && part <= most[i]) ? both : null;
	}
</script>

<div>
	<div class="flex flex-wrap gap-2">
		<label class="flex min-w-0 grow basis-32 flex-col gap-1"><span class="font-semibold">{names[0]}</span><MoneyField bind:input bind:value={() => shown(0), (text) => type(0, text)} />{#if notes[0]}<span class="text-sm text-muted">{notes[0]}</span>{/if}</label>
		<label class="flex min-w-0 grow basis-32 flex-col gap-1"><span class="font-semibold">{names[1]}</span><MoneyField bind:value={() => shown(1), (text) => type(1, text)} />{#if notes[1]}<span class="text-sm text-muted">{notes[1]}</span>{/if}</label>
	</div>
	<div role="alert"><FieldError {id} text={typed?.text && !parts ? wrong : ''} /></div>
</div>
