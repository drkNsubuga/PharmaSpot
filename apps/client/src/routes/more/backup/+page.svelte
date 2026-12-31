<script lang="ts">
	import { t } from '#lib/text.svelte.ts';
	import BackupList from '#lib/features/backup/BackupList.svelte';
	import Page from '#lib/ui/Page.svelte';
</script>

<Page title={t('backups')}>
	<p class="max-w-3xl text-muted">{t('backup_help')}</p>
	<BackupList />
</Page>
