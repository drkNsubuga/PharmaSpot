<script lang="ts">
	import { page } from '$app/state';
	import { theme } from '../theme.svelte.ts';
	import { t } from '../text.svelte.ts';
	import Icon, { type IconName } from './Icon.svelte';
	const places: [string, IconName][] = [['/', 'sell'], ['/stock', 'stock'], ['/receive', 'purchases'], ['/reports', 'reports'], ['/more', 'more']];
	const here = (path: string) => (path === '/' ? ['/', '/refund'].includes(page.url.pathname) : page.url.pathname.startsWith(path));
</script>

<nav aria-label={t('menu')} class="order-last flex shrink-0 gap-1 border-t border-line bg-surface p-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] md:order-none md:w-[5.25rem] md:flex-col md:border-e md:border-t-0 md:px-2 md:py-4">
	<img src={theme.dark ? '/mark-dark.svg' : '/mark.svg'} alt="PharmaSpot" class="mb-3 hidden size-9 self-center md:block" />
	{#each places as [path, name] (path)}
		<a href={path} aria-current={here(path) ? 'page' : undefined} class="flex min-h-14 min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-xl text-[0.8125rem] md:flex-none {here(path) ? 'bg-soft font-bold text-brand' : 'text-muted'}">
			<Icon {name} />
			<span class="max-w-full truncate">{t(`nav_${name as 'sell'}`)}</span>
		</a>
	{/each}
</nav>
