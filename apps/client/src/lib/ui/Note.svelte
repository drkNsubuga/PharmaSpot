<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from './Icon.svelte';
	type Tone = 'info' | 'good' | 'warn' | 'bad';
	type Props = { tone?: Tone; title?: string; action?: string; onaction?: () => void; children?: Snippet; alert?: boolean };
	let { tone = 'info', title, action, onaction, children, alert = false }: Props = $props();
	const looks = { info: 'bg-soft text-ink', good: 'bg-good-bg text-good', warn: 'bg-warn-bg text-warn', bad: 'bg-bad-bg text-bad' };
</script>

<div role={alert ? 'alert' : 'status'} class="flex min-h-13 items-center gap-3 rounded-[0.875rem] py-1 ps-4 pe-1.5 {looks[tone]}">
	{#if tone !== 'info'}<Icon name={tone === 'good' ? 'tick' : tone === 'warn' ? 'warn' : 'stop'} />{/if}
	<span class="min-w-0 flex-1 py-2">{#if title}<b>{title}</b>{/if} {@render children?.()}</span>
	{#if action}
		<button type="button" onclick={onaction} class="min-h-11 shrink-0 rounded-[0.625rem] border-[1.5px] border-current px-3.5 font-bold">{action}</button>
	{/if}
</div>
