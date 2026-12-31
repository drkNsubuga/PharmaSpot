<script lang="ts">
	import { current, ltr, t } from '#lib/text.svelte.ts';
	import { HOME, MANUAL, version } from '#lib/version.svelte.ts';
	import Button from '#lib/ui/Button.svelte';
	import Chips from '#lib/ui/Chips.svelte';
	import Note from '#lib/ui/Note.svelte';
	import Page from '#lib/ui/Page.svelte';
	import WebLink from '#lib/ui/WebLink.svelte';

	const agent = navigator.userAgent;
	const system = /Windows/.test(agent) ? 'Windows' : /Mac/.test(agent) ? 'Mac' : /Android/.test(agent) ? 'Android' : 'Linux';
	/** What helps to find a mistake. Nothing in it is about the shop or its customers. */
	const details = $derived(`PharmaSpot ${version.mine}, ${system}, ${current()}, ${innerWidth}×${innerHeight}`);
	const report = $derived(`${HOME}/issues/new?${new URLSearchParams({ template: 'bug.yml', version: version.mine, system })}`);
	let copied = $state(false);
	const copy = () => navigator.clipboard.writeText(details).then(() => (copied = true), () => (copied = false));
</script>

<Page title={t('help')}>
	<div class="grid max-w-5xl gap-3.5 md:grid-cols-2">
		<section class="card flex flex-col items-start gap-4 p-5 md:col-span-2" aria-labelledby="version">
			<h2 id="version">{t('version_mine', { version: ltr(version.mine) })}</h2>
			{#if version.next}
				<p><b>{t('version_new', { version: ltr(version.next) })}</b><br />{t('version_new_help')}</p>
				<WebLink href={version.address}>{t('version_see')}</WebLink>
			{:else}
				<p role="status" class={version.state === 'done' ? 'font-semibold text-good' : 'text-muted'}>{t(version.state === 'done' ? 'version_newest' : version.state === 'offline' ? 'version_offline' : version.state === 'looking' ? 'version_looking' : 'version_unknown')}</p>
				<Button disabled={version.state === 'looking'} onclick={() => version.look()}>{t('version_look')}</Button>
			{/if}
			<div class="flex w-full flex-wrap items-center gap-x-8 gap-y-3 border-t border-line pt-4">
				<div class="me-auto min-w-0 flex-1 basis-64"><b>{t('version_auto')}</b><p class="text-muted">{t('version_auto_help')}</p></div>
				<Chips label={t('version_auto')} options={[[true, t('on')], [false, t('off')]]} value={version.automatic} pick={(on) => version.setAutomatic(on)} />
			</div>
		</section>

		<section class="card flex flex-col gap-4 p-5" aria-labelledby="need">
			<div><h2 id="need">{t('help_need')}</h2><p class="text-muted">{t('help_opens')}</p></div>
			<WebLink href={MANUAL}>{t('help_manual')}</WebLink>
			<WebLink href="{HOME}/discussions">{t('help_ask')}</WebLink>
			<WebLink href={report}>{t('help_report')}</WebLink>
			<WebLink href="{HOME}/issues/new?template=idea.yml">{t('help_idea')}</WebLink>
			<Note tone="warn">{t('help_public')}</Note>
		</section>

		<section class="card flex flex-col items-start gap-4 p-5" aria-labelledby="about">
			<h2 id="about">{t('about')}</h2>
			<p>{t('about_by', { company: ltr('Patterns Digital Limited'), person: ltr('Nsubuga Derrick') })}</p>
			<p>{t('about_free', { licence: ltr('GNU Affero General Public License, version 3 (AGPL-3.0)') })}</p>
			<p class="text-muted">{t('about_built', { names: ltr('Rust, SQLite, Tauri, Svelte') })}<br />{t('about_copyright', { owner: ltr('© 2026 Patterns Digital Limited') })}</p>
			<div class="flex flex-wrap items-center gap-x-5 gap-y-2"><Button href="/more/help/licences">{t('licences')}</Button><WebLink kind="quiet" href={HOME}>{t('about_source')}</WebLink><WebLink kind="quiet" href="{HOME}/graphs/contributors">{t('about_people')}</WebLink></div>
			<div class="mt-auto w-full border-t border-line pt-4"><b>{t('help_details')}</b><p class="mb-3 text-muted select-all">{ltr(details)}</p><Button onclick={copy}>{copied ? t('help_copied') : t('help_copy')}</Button></div>
		</section>
	</div>
</Page>
