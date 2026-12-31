<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { call, isDesktop, pickFolder } from '../../core.ts';
	import type { Backups } from '../../bindings/Backups.ts';
	import { forgetUnfinished } from '../../draft.ts';
	import { ownerDid } from '../../owner.svelte.ts';
	import { attempt } from '../../problem.svelte.ts';
	import { app, clockTime, fullDay } from '../../shop.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Note from '../../ui/Note.svelte';
	import { sale } from '../sell/sale.svelte.ts';

	let all = $state<Backups | null>(null);
	let chosen = $state('');
	let made = $state('');
	const load = async () => (all = await attempt(() => call('backups', {})));
	onMount(load);

	async function backup() {
		const name = await attempt(() => call('backup_now', {}));
		if (name) made = name;
		await load();
	}
	async function restore() {
		if (!(await ownerDid(t('why_restore'), () => call('restore', { name: chosen })))) return;
		forgetUnfinished();
		sale.clear(); // it may hold products that this copy does not know
		await app.refresh();
		goto('/');
	}
	async function second(folder: string) {
		made = '';
		await ownerDid(t('why_second'), () => call('backup_second', { folder }));
		await load();
	}
	async function choose() {
		const folder = await attempt(pickFolder);
		if (folder) await second(folder);
	}
	const size = (bytes: number) => ltr(`${(bytes / 1_000_000).toFixed(1)} MB`);
	const plain = (name: string) => ltr(name.replace(/^PharmaSpot (\S+) (\d\d)(\d\d).*$/, '$1, $2:$3').replace(/\.db$/, ''));
</script>

{#if made}<Note tone="good" title={t('backup_done')}>{plain(made)}</Note>{/if}
{#if all}
	<p class="max-w-3xl">{t('backup_where')} <b class="break-all select-all">{ltr(all.folder)}</b></p>
	{#if app.shop}<Button kind="main" class="self-start" onclick={backup}>{t('backup_now')}</Button>{:else}<Button class="self-start" onclick={load}>{t('look_again')}</Button>{/if}
	{#if app.shop}
		<section class="card flex max-w-3xl flex-col items-start gap-3 p-5" aria-labelledby="second">
			<h2 id="second">{t('second_title')}</h2>
			{#if all.second}
				<b class="break-all select-all">{ltr(all.second.folder)}</b>
				<Note tone={all.second.there ? 'good' : 'warn'}>{all.second.there ? t('second_last', { when: `${fullDay(all.second.at)}, ${clockTime(all.second.at)}` }) : t('second_away', { when: fullDay(all.second.at) })}</Note>
				<div class="flex flex-wrap gap-2">{#if isDesktop()}<Button onclick={choose}>{t('second_other')}</Button>{/if}<Button kind="quiet" onclick={() => second('')}>{t('second_stop')}</Button></div>
			{:else}
				<p>{t('second_help')}</p>
				{#if isDesktop()}<Button onclick={choose}>{t('second_choose')}</Button>{/if}
			{/if}
		</section>
	{/if}
	<ul class="card max-w-3xl" aria-label={t('backups')}>
		{#each all.list as b (b.name)}
			<li class="flex flex-wrap items-center gap-3 border-b border-line px-4 py-2.5 last:border-b-0">
				<b class="flex-1 tabular-nums">{plain(b.name)}</b><span class="text-muted">{size(b.size)}</span>
				{#if chosen === b.name}
					<div class="note flex basis-full flex-wrap items-center gap-2.5 bg-warn-bg text-warn"><span class="flex-1 basis-60">{app.shop ? t('restore_sure') : t('restore_new')}</span><Button onclick={() => (chosen = '')}>{t('back')}</Button><Button kind="main" onclick={restore}>{t('restore')}</Button></div>
				{:else}<Button onclick={() => (chosen = b.name)}>{t('restore')}…</Button>{/if}
			</li>
		{:else}<li class="px-5 py-8 text-center text-muted">{t('no_backups')}</li>{/each}
	</ul>
{/if}
