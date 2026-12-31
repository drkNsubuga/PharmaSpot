<script lang="ts">
	import { goto } from '$app/navigation';
	import { call } from '#lib/core.ts';
	import { attempt, problem } from '#lib/problem.svelte.ts';
	import { CURRENCY_OF, decimalsOf } from '#lib/currency.ts';
	import { app, countries } from '#lib/shop.svelte.ts';
	import { theme } from '#lib/theme.svelte.ts';
	import { current, ltr, t } from '#lib/text.svelte.ts';
	import BackupList from '#lib/features/backup/BackupList.svelte';
	import Currency from '#lib/features/shop/Currency.svelte';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Language from '#lib/ui/Language.svelte';
	import Note from '#lib/ui/Note.svelte';

	/** The four most likely countries are one tap. The rest are in a list. */
	const options: [string, string][] = [...countries().slice(0, 4), ['other', t('another_country')]];

	let restoring = $state(false);
	let step = $state(1);
	let name = $state('');
	let country = $state('UG');
	let other = $state(false);
	let currency = $state('UGX');
	let decimals = $state(0);
	let pin = $state('');
	let again = $state('');
	let code = $state('');
	const differs = $derived(again.length === 4 && again !== pin);
	const digits = (s: string) => s.replace(/\D/g, '').slice(0, 4);

	async function finish() {
		const input = { name, country, currency, decimals, language: current(), time_zone: Intl.DateTimeFormat().resolvedOptions().timeZone, pin };
		const made = await attempt(() => call('setup', { input }));
		if (made) {
			code = made;
			step = 3;
		}
	}
	async function start(path: string) {
		await app.refresh();
		await goto(path);
	}
</script>

<svelte:head><title>{t('setup_title')} · PharmaSpot</title></svelte:head>

<div class="flex min-h-0 flex-1 flex-col overflow-auto md:flex-row">
	<main class="flex min-w-0 flex-1 flex-col gap-6 bg-surface px-[clamp(1.25rem,6vw,5.5rem)] py-9">
		<img src={theme.dark ? '/wordmark-dark.svg' : '/wordmark.svg'} alt="PharmaSpot" class="w-48" />
		<p class="flex items-center gap-2.5 text-muted">
			{#each [1, 2, 3] as n (n)}<span aria-hidden="true" class="h-2 w-16 rounded {n <= step ? 'bg-fill' : 'bg-line'}"></span>{/each}
			{t('step_of', { step, count: 3 })}
		</p>
		{#if problem.text}<Note tone="bad" alert>{problem.text}</Note>{/if}

		{#if restoring}
			<h1 class="text-[2rem] leading-tight">{t('restore_title')}</h1>
			<p class="max-w-lg text-lg">{t('restore_how')}</p>
			<BackupList />
			<Button class="mt-auto max-w-md" onclick={() => (restoring = false)}>{t('back')}</Button>
		{:else if step === 1}
			<form class="contents" onsubmit={(e) => { e.preventDefault(); if (name.trim()) step = 2; }}>
				<Language />
				<h1 class="text-[2rem] leading-tight">{t('setup_shop')}</h1>
				<label class="flex max-w-md flex-col gap-1.5"><b>{t('shop_name')}</b><input class="field h-13 text-lg" bind:value={name} autocomplete="organization" /></label>
				<div class="flex flex-col gap-2"><b>{t('country')}</b><Chips label={t('country')} {options} value={other ? 'other' : country} pick={(c) => { other = c === 'other'; country = other ? 'GH' : c; currency = CURRENCY_OF[country]; decimals = decimalsOf(currency); }} /></div>
				{#if other}<div class="max-w-2xl"><Currency bind:country bind:currency bind:decimals /></div>{/if}
				<Button kind="main" type="submit" disabled={!name.trim()} class="mt-auto max-w-md">{t('continue')}</Button>
				<Button kind="quiet" class="self-start" onclick={() => (restoring = true)}>{t('have_backup')}</Button>
			</form>
		{:else if step === 2}
			<form class="contents" onsubmit={(e) => { e.preventDefault(); finish(); }}>
				<h1 class="text-[2rem] leading-tight">{t('setup_pin')}</h1>
				<p class="max-w-lg text-lg">{t('setup_pin_help')}</p>
				<div class="flex flex-wrap gap-4">
					<label class="flex flex-col gap-1.5"><b>{t('four_digits')}</b><input class="field h-13 w-44 text-center text-2xl tracking-[0.35em]" type="password" inputmode="numeric" autocomplete="new-password" bind:value={() => pin, (v) => (pin = digits(v))} /></label>
					<label class="flex flex-col gap-1.5"><b>{t('once_more')}</b><input class="field h-13 w-44 text-center text-2xl tracking-[0.35em]" type="password" inputmode="numeric" autocomplete="new-password" bind:value={() => again, (v) => (again = digits(v))} /></label>
				</div>
				<p role="alert" class="min-h-6 font-semibold text-bad">{differs ? t('pins_differ') : ''}</p>
				<div class="mt-auto flex max-w-md gap-2.5"><Button class="min-h-14" onclick={() => (step = 1)}>{t('back')}</Button><Button kind="main" type="submit" disabled={pin.length < 4 || pin !== again} class="flex-1">{t('continue')}</Button></div>
			</form>
		{:else}
			<h1 class="text-[2rem] leading-tight">{t('shop_ready', { name })}</h1>
			<div class="note max-w-lg bg-warn-bg text-warn"><b>{t('recovery_write')}</b><p class="my-2 text-2xl font-bold tracking-wide select-all" data-testid="recovery">{ltr(code)}</p>{t('recovery_keep')}</div>
			<div class="mt-auto flex max-w-md flex-col gap-2.5"><Button kind="main" onclick={() => start('/stock/product')}>{t('add_first_product')}</Button><Button onclick={() => start('/more/move')}>{t('move_title')}</Button><Button onclick={() => start('/')}>{t('go_to_sell')}</Button></div>
		{/if}
	</main>
	<aside aria-label={t('receipt_preview')} class="hidden w-[clamp(18rem,32vw,28rem)] flex-col items-center justify-center gap-5 bg-[#1450e0] p-6 lg:flex">
		<div class="flex w-full max-w-72 flex-col gap-3.5 rounded-md bg-white px-6 py-7 text-[#14202e] tabular-nums">
			<strong class="text-center text-xl break-words">{name.trim() || t('your_shop')}</strong>
			<div class="flex justify-between border-t-2 border-dashed border-[#75849a] pt-3.5"><span>{ltr('Paracetamol 500 mg × 3')}</span></div>
			<div class="flex justify-between border-t-2 border-dashed border-[#75849a] pt-3.5 text-lg font-bold"><span>{t('total')}</span><span>{ltr(`${currency} ${(3000).toLocaleString('en-US', { minimumFractionDigits: decimals })}`)}</span></div>
		</div>
		<span class="text-white">{t('receipt_preview')}</span>
	</aside>
</div>
