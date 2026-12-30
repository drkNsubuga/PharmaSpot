<script lang="ts">
	import { t, type Key } from '#lib/text.svelte.ts';
	import Icon, { type IconName } from '#lib/ui/Icon.svelte';
	import Page from '#lib/ui/Page.svelte';
	const places: [string, IconName, Key, Key][] = [
		['/refund', 'receipt', 'receipts_refunds', 'receipts_refunds_help'],
		['/more/cash', 'cash', 'cash_up', 'cash_up_help'],
		['/stock/count', 'count', 'count_stock', 'count_sub'],
		['/more/backup', 'backup', 'backups', 'backups_help'],
		['/more/settings', 'settings', 'settings', 'settings_help']
	];
</script>

<Page title={t('nav_more')}>
	<div class="grid max-w-5xl grid-cols-[repeat(auto-fill,minmax(min(100%,18rem),1fr))] gap-3.5">
		{#each places as [href, icon, name, help] (href)}
			<a {href} class="card flex min-h-23 items-center gap-4 px-5 py-4"><span class="text-brand"><Icon name={icon} /></span><span><b class="text-[1.0625rem]">{t(name)}</b><br /><span class="text-muted">{t(help)}</span></span></a>
		{/each}
	</div>
</Page>
