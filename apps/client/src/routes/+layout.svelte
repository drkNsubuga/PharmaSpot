<script lang="ts">
	import '../app.css';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { app } from '#lib/shop.svelte.ts';
	import { current, t } from '#lib/text.svelte.ts';
	import PrintedReceipt from '#lib/features/sell/PrintedReceipt.svelte';
	import '#lib/theme.svelte.ts';
	import Nav from '#lib/ui/Nav.svelte';
	import OwnerDialog from '#lib/ui/OwnerDialog.svelte';

	let { children } = $props();
	let failed = $state('');
	app.refresh().catch((e) => (failed = JSON.stringify(e)));
	const setup = $derived(page.url.pathname === '/setup');
	$effect(() => {
		if (app.ready && !app.shop && !setup) goto('/setup' + location.search);
	});
</script>

<!-- A picture dropped beside its box must not replace the whole app. -->
<svelte:window ondragover={(e) => e.preventDefault()} ondrop={(e) => e.preventDefault()} />

{#if failed}
	<main class="m-auto flex min-h-dvh max-w-md flex-col justify-center gap-3 p-6"><h1>{t('cannot_open')}</h1><p>{t('cannot_open_help')}</p><p class="text-muted select-all">{failed}</p></main>
{:else if app.ready}
	<div class="flex h-dvh flex-col md:flex-row print:hidden">
		{#if !setup}<Nav />{/if}
		<!-- Until there is a shop, only the setup page may ask the core for anything. -->
		{#key current()}{#if app.shop || setup}{@render children()}{/if}{/key}
	</div>
	<OwnerDialog />
	<PrintedReceipt />
{/if}
