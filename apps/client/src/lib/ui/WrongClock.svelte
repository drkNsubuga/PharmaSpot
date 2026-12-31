<script lang="ts">
	import type { ClockDoubt } from '../bindings/ClockDoubt.ts';
	import { call } from '../core.ts';
	import { ownerDid } from '../owner.svelte.ts';
	import { attempt } from '../problem.svelte.ts';
	import { app, fullDay } from '../shop.svelte.ts';
	import { t } from '../text.svelte.ts';
	import Button from './Button.svelte';
	import Note from './Note.svelte';
	/** Behind: a line above the page, and selling goes on. Ahead: a question instead of the page. */
	let { doubt }: { doubt: ClockDoubt } = $props();
	let help = $state<HTMLDialogElement>();
	const when = $derived(fullDay(doubt.computer, true));

	async function right() {
		const act = () => call('clock_right', {});
		if (doubt.ahead ? (await attempt(async () => (await act(), true))) : await ownerDid(t('why_clock'), act)) {
			help?.close();
			await app.checkClock();
		}
	}
</script>

{#if doubt.ahead}
	<main class="m-auto flex max-w-lg flex-col gap-4 overflow-auto p-6">
		<h1>{t('clock_ahead')}</h1>
		<p class="text-2xl font-bold">{when}</p>
		<p>{t('clock_ahead_help', { last: fullDay(doubt.last) })}</p>
		<Button kind="main" onclick={right}>{t('clock_yes')}</Button>
		<Button onclick={() => help?.showModal()}>{t('clock_no')}</Button>
	</main>
{:else}
	<div class="shrink-0 px-3.5 pt-3.5 md:px-5 md:pb-3.5"><Note tone="warn" alert title={t('clock_behind')} action={t('clock_correct')} onaction={() => help?.showModal()}>{t('clock_behind_help', { computer: when })}</Note></div>
{/if}

<dialog bind:this={help} aria-labelledby="clock-title" class="m-auto w-[min(28rem,calc(100vw-1.5rem))] rounded-3xl bg-surface p-6 text-ink backdrop:bg-[#081220]/50">
	<div class="flex flex-col gap-4">
		<h2 id="clock-title">{t('clock_how')}</h2>
		<ol class="flex list-decimal flex-col gap-2 ps-6"><li>{t('clock_step_open')}</li><li>{t('clock_step_set')}</li><li>{t('clock_step_back')}</li></ol>
		<p class="text-muted">{t('clock_battery')}</p>
		{#if doubt.possible && !doubt.ahead}<p>{t('clock_last', { last: fullDay(doubt.last) })}</p>{/if}
		<Button kind="main" onclick={() => help?.close()}>{t('close')}</Button>
		{#if doubt.possible && !doubt.ahead}<Button kind="quiet" onclick={right}>{t('clock_is_right')}</Button>{/if}
	</div>
</dialog>
