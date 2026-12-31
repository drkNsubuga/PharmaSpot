<script lang="ts">
	import Icon from './Icon.svelte';
	type Props = { value: string; label: string; oninput?: () => void; onsubmit?: () => void; onkeydown?: (e: KeyboardEvent) => void; input?: HTMLInputElement; icon?: 'search' | 'scan' };
	let { value = $bindable(), label, oninput, onsubmit, onkeydown, input = $bindable(), icon = 'search' }: Props = $props();
</script>

<form
	class="min-w-0 flex-1"
	onsubmit={(e) => {
		e.preventDefault();
		onsubmit?.();
	}}
>
	<label class="flex h-13 items-center gap-3 rounded-[0.875rem] border-[1.5px] border-edge bg-surface px-4 focus-within:outline-3 focus-within:outline-brand">
		<Icon name={icon} />
		<input bind:this={input} bind:value aria-label={label} placeholder={label} {oninput} {onkeydown} autocomplete="off" spellcheck="false" class="h-full min-w-0 flex-1 bg-transparent text-[1.0625rem] outline-none" />
	</label>
</form>
