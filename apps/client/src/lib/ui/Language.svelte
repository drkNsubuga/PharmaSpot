<script lang="ts">
	import { current, LANGUAGES, setLanguage, t } from '../text.svelte.ts';
	import Chips from './Chips.svelte';
	/** Each language stands in its own words, so people find theirs even when the screen shows another one. */
	const options = Object.entries(LANGUAGES).filter(([, l]) => l.name).map(([code, l]) => [code, l.name] as [string, string]);
	function choose(code: string) {
		localStorage.setItem('language', code);
		setLanguage(code);
	}
</script>

<div class="flex flex-col gap-1.5">
	<span class="text-sm font-semibold">{t('language')}</span>
	<Chips label={t('language')} {options} value={current()} pick={choose} />
	{#if !LANGUAGES[current()]?.checked}<p class="max-w-md text-sm text-muted">{t('language_new')}</p>{/if}
</div>
