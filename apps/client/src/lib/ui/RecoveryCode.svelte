<script lang="ts">
	import { ltr, t } from '../text.svelte.ts';
	import Button from './Button.svelte';
	import FieldError from './FieldError.svelte';
	/** Shows a new code once, then asks for its end: a code that is not on paper helps nobody. */
	let { code, done }: { code: string; done: () => void } = $props();
	let checking = $state(false);
	let typed = $state('');
	const end = $derived(code.slice(-4));
	const wrong = $derived(typed.length === 4 && typed !== end);
	const type = (text: string) => {
		typed = text.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 4);
	};
</script>

{#if checking}
	<form class="flex max-w-lg flex-col gap-4" onsubmit={(e) => { e.preventDefault(); if (typed === end) done(); }}>
		<!-- svelte-ignore a11y_autofocus -->
		<label class="flex flex-col gap-1.5"><b>{t('recovery_check')}</b><span class="text-muted">{t('recovery_check_help')}</span><input autofocus class="field h-13 w-44 text-center text-2xl tracking-[0.3em] uppercase" autocomplete="off" aria-invalid={wrong} aria-describedby="recovery-wrong" bind:value={() => typed, type} /></label>
		<FieldError id="recovery-wrong" text={wrong ? t('recovery_differs') : ''} />
		<Button kind="main" type="submit" disabled={typed !== end}>{t('continue')}</Button>
		<Button onclick={() => { checking = false; typed = ''; }}>{t('recovery_again')}</Button>
	</form>
{:else}
	<div class="flex max-w-lg flex-col gap-4">
		<div class="note bg-warn-bg text-warn"><b>{t('recovery_write')}</b><p class="my-2 text-2xl font-bold tracking-wide select-all" data-testid="recovery">{ltr(code)}</p>{t('recovery_keep')}</div>
		<Button kind="main" onclick={() => (checking = true)}>{t('i_wrote_it_down')}</Button>
	</div>
{/if}
