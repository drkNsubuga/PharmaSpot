<script lang="ts">
	import { ltr, t, type Key } from '#lib/text.svelte.ts';
	import Icon, { type IconName } from '#lib/ui/Icon.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import { sound } from '#lib/sound.ts';
	import { theme } from '#lib/theme.svelte.ts';
	import Language from '#lib/ui/Language.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import { version } from '#lib/version.svelte.ts';
	import { goto } from '$app/navigation';
	type Place = [string, IconName, Key, Key];
	const groups: [Key, Place[]][] = [
		[
			'more_daily',
			[
				['/refund', 'search', 'receipts_refunds', 'receipts_refunds_help'],
				['/more/cash', 'cash', 'cash_up', 'cash_up_help'],
				['/more/drawer', 'drawer', 'drawer', 'drawer_card'],
				['/stock/count', 'count', 'count_stock', 'count_sub'],
				['/more/past', 'history', 'past', 'past_card']
			]
		],
		[
			'more_setup',
			[
				['/more/recall', 'stop', 'recall', 'recall_card'],
				['/more/many', 'stock', 'many', 'many_card'],
				['/more/settings', 'settings', 'settings', 'settings_help'],
				['/more/receipt', 'receipt', 'receipt', 'receipt_card_help'],
				['/more/backup', 'backup', 'backups', 'backups_help'],
				['/more/spreadsheets', 'sheet', 'sheets', 'sheets_card'],
				['/more/move', 'purchases', 'move_title', 'move_card_help'],
				['/more/help', 'help', 'help', 'help_card']
			]
		]
	];
</script>

<Page title={t('nav_more')}>
	{#if version.next}<div class="max-w-5xl"><Note title={t('version_new', { version: ltr(version.next) })} action={t('job_see')} onaction={() => goto('/more/help')}>{t('version_new_help')}</Note></div>{/if}
	{#each groups as [title, places] (title)}
		<section class="flex max-w-5xl flex-col gap-2.5" aria-labelledby={title}>
			<h2 id={title}>{t(title)}</h2>
			<div class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,18rem),1fr))] gap-3.5">
				{#each places as [href, icon, name, help] (href)}
					<a {href} class="card flex min-h-23 items-center gap-4 px-5 py-4"><span class="text-brand"><Icon name={icon} /></span><span><b class="text-[1.0625rem]">{t(name)}</b><br /><span class="text-muted">{t(help)}</span></span></a>
				{/each}
			</div>
		</section>
	{/each}
	<section class="card mt-2 flex max-w-5xl flex-wrap items-center gap-x-8 gap-y-4 p-5" aria-labelledby="here">
		<div class="me-auto"><h2 id="here">{t('this_computer')}</h2><p class="text-muted">{t('this_computer_help')}</p></div>
		<Language />
		<div class="flex flex-col gap-1.5"><span class="text-sm font-semibold">{t('look')}</span><Chips label={t('look')} options={[['auto', t('look_auto')], ['light', t('look_light')], ['dark', t('look_dark')]]} value={theme.look} pick={(l) => theme.setLook(l)} /></div>
		<div class="flex flex-col gap-1.5"><span class="text-sm font-semibold">{t('scan_sounds')}</span><Chips label={t('scan_sounds')} options={[[true, t('on')], [false, t('off')]]} value={theme.sounds} pick={(on) => { theme.setSounds(on); sound('added'); }} /></div>
	</section>
</Page>
