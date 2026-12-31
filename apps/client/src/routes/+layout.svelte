<script lang="ts">
	import '../app.css';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { isCoreError } from '#lib/core.ts';
	import { app } from '#lib/shop.svelte.ts';
	import { current, t } from '#lib/text.svelte.ts';
	import PrintedReceipt from '#lib/features/sell/PrintedReceipt.svelte';
	import '#lib/theme.svelte.ts';
	import Nav from '#lib/ui/Nav.svelte';
	import OwnerDialog from '#lib/ui/OwnerDialog.svelte';
	import WrongClock from '#lib/ui/WrongClock.svelte';
	import WebLink from '#lib/ui/WebLink.svelte';
	import { HOME, version } from '#lib/version.svelte.ts';

	let { children } = $props();
	let failed = $state('');
	app.refresh().catch((e) => (failed = JSON.stringify(e)));
	const setup = $derived(page.url.pathname === '/setup');
	$effect(() => {
		if (app.ready && !app.shop && !setup) goto('/setup' + location.search);
	});

	// The date can become wrong or right at any time, for example after the computer slept.
	const look = () => {
		if (!app.ready) return;
		app.checkClock().catch(() => {});
		version.lookIfDue();
	};
	/** What was loading when the date jumped loads again after the answer, so its refusal is not a mistake. */
	const asked = (e: PromiseRejectionEvent) => isCoreError(e.reason) && e.reason.code === 'clock_ahead' && e.preventDefault();
	$effect(() => {
		const timer = setInterval(look, app.clock ? 3000 : 300_000);
		window.addEventListener('clock_ahead', look);
		return () => {
			clearInterval(timer);
			window.removeEventListener('clock_ahead', look);
		};
	});
</script>

<!-- A picture dropped beside its box must not replace the whole app. -->
<svelte:window onfocus={look} onunhandledrejection={asked} ondragover={(e) => e.preventDefault()} ondrop={(e) => e.preventDefault()} />

{#if failed}
	<main class="m-auto flex min-h-dvh max-w-md flex-col justify-center gap-3 p-6"><h1>{t('cannot_open')}</h1><p>{t('cannot_open_help')}</p><p class="text-muted select-all">{failed}</p><WebLink href="{HOME}/issues/new?template=bug.yml">{t('help_report')}</WebLink></main>
{:else if app.ready}
	<div class="flex h-dvh flex-col md:flex-row print:hidden">
		{#if !setup && !app.clock?.ahead}<Nav />{/if}
		<!-- Until there is a shop, only the setup page may ask the core for anything. -->
		{#key current()}
			{#if app.clock?.ahead}<WrongClock doubt={app.clock} />
			{:else if app.shop || setup}
				<div class="flex min-h-0 min-w-0 flex-1 flex-col">{#if app.clock}<WrongClock doubt={app.clock} />{/if}{@render children()}</div>
			{/if}
		{/key}
	</div>
	<OwnerDialog />
	<PrintedReceipt />
{/if}
