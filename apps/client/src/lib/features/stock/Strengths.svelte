<script lang="ts">
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { call } from '../../core.ts';
	import type { StrengthIdea } from '../../bindings/StrengthIdea.ts';
	import { ownerDid } from '../../owner.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import Chips from '../../ui/Chips.svelte';
	import FieldError from '../../ui/FieldError.svelte';
	import Note from '../../ui/Note.svelte';
	import SearchField from '../../ui/SearchField.svelte';

	/** So few that somebody can really compare them. After saving, the next ones move up. */
	const ROWS = 50;
	interface New { name: string; strength: string }
	let ideas = $state.raw<StrengthIdea[] | null>(null);
	/** What the owner typed instead of the suggestion. */
	let typed = $state<Record<string, New>>({});
	let query = $state('');
	let filter = $state<'sure' | 'unsure'>('sure');
	let message = $state('');
	const ticked = new SvelteSet<string>();
	const having = (sure: boolean) => ideas?.filter((i) => !!i.strength === sure) ?? [];
	const found = $derived(having(filter === 'sure').filter((i) => query.toLowerCase().split(/\s+/).every((w) => i.was.toLowerCase().includes(w))));
	const shown = $derived(found.slice(0, ROWS));
	const fine = $derived(shown.filter((i) => i.strength && !i.same));
	const now = (i: StrengthIdea): New => typed[i.id] ?? i;

	async function load() {
		let all: StrengthIdea[] = [];
		if (await ownerDid(t('why_many'), async () => (all = await call('strengths', {})))) ideas = all;
	}
	onMount(async () => {
		await load();
		if (!having(true).length && having(false).length) filter = 'unsure';
	});

	function tick(id: string, on: boolean) {
		message = '';
		if (on) ticked.add(id);
		else ticked.delete(id);
	}
	/** Whoever corrects a line means it. */
	function put(i: StrengthIdea, what: keyof New, text: string) {
		typed[i.id] = { name: now(i).name, strength: now(i).strength, [what]: text };
		tick(i.id, true);
	}
	/** 500 typed as 50 would harm somebody. "1 000" and "1000" are the same. */
	function otherNumbers(i: StrengthIdea): boolean {
		const runs = (s: string) => s.match(/[\d٠-٩]+/g) ?? [];
		const [old, next] = [runs(i.was), runs(`${now(i).name} ${now(i).strength}`)];
		return old.length > 0 && old.join('') !== next.join('') && old.toSorted().join(' ') !== next.toSorted().join(' ');
	}
	async function save() {
		const list = (ideas ?? []).filter((i) => ticked.has(i.id)).map((i) => ({ id: i.id, was: i.was, name: now(i).name, strength: now(i).strength }));
		const saved = await ownerDid(t('why_many'), () => call('products_strength', { list }));
		document.querySelector('h1')?.scrollIntoView(); // what went wrong stands there, and the next lines
		if (!saved) return;
		ticked.clear();
		typed = {};
		await load();
		message = t('strength_done', { count: list.length });
	}
</script>

{#if message}<div class="max-w-5xl"><Note tone="good">{message}</Note></div>{/if}
{#if ideas && !ideas.length}
	<p class="px-5 py-9"><b>{t('strength_all')}</b></p>
{:else if ideas}
	<div class="max-w-5xl"><Note tone="warn">{t(filter === 'sure' ? 'strength_help' : 'strength_unsure_help')}</Note></div>
	<div class="flex max-w-5xl"><SearchField bind:value={query} label={t('stock_search')} /></div>
	<Chips label={t('show')} options={[['sure', t('strength_sure', { count: having(true).length })], ['unsure', t('strength_unsure', { count: having(false).length })]]} bind:value={filter} />
	<div class="sticky top-0 z-1 flex max-w-5xl flex-wrap items-center gap-2 bg-bg py-2">
		<b role="status">{t('vat_ticked', { count: ticked.size })}</b>
		<Button disabled={!ticked.size} onclick={save}>{t('save')}</Button>
		<span class="ms-auto flex flex-wrap">{#if ticked.size}<Button kind="quiet" onclick={() => ticked.clear()}>{t('vat_untick')}</Button>{/if}{#if fine.length}<Button kind="quiet" onclick={() => fine.forEach((i) => tick(i.id, true))}>{t('strength_tick', { count: fine.length })}</Button>{/if}</span>
	</div>
	{#if shown.length}
		<div class="card max-w-5xl overflow-x-auto">
			<table class="rows">
				<thead><tr><th scope="col" class="w-[38%]">{t('strength_now')}</th><th scope="col">{t('strength_name')}</th><th scope="col" class="w-[24%]">{t('strength')}</th></tr></thead>
				<tbody>
					{#each shown as i (i.id)}
						{const wrong = $derived([i.same && !typed[i.id] ? t('strength_same', { name: ltr(i.same) }) : '', otherNumbers(i) ? t('strength_numbers') : ''].filter(Boolean).join(' '))}
						<tr class={ticked.has(i.id) ? 'bg-soft' : ''}>
							<th scope="row" class="wrap-anywhere"><label class="flex min-h-11 cursor-pointer items-center gap-3.5"><input type="checkbox" checked={ticked.has(i.id)} onchange={(e) => tick(i.id, e.currentTarget.checked)} class="size-5 shrink-0 accent-fill" /><b class="min-w-0 wrap-anywhere">{ltr(i.was)}</b></label><FieldError id="wrong-{i.id}" text={wrong} /></th>
							<td data-label={t('strength_name')} class="max-md:basis-full"><input class="field" aria-label={t('strength_name_for', { name: ltr(i.was) })} aria-describedby="wrong-{i.id}" bind:value={() => now(i).name, (v) => put(i, 'name', v)} autocomplete="off" /></td>
							<td data-label={t('strength')} class="max-md:basis-full"><input class="field font-bold" aria-label={t('strength_for', { name: ltr(i.was) })} aria-describedby="wrong-{i.id}" bind:value={() => now(i).strength, (v) => put(i, 'strength', v)} autocomplete="off" /></td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if found.length > ROWS}<p class="text-muted">{t('and_more', { count: found.length - ROWS })}</p>{/if}
	{:else}<p class="px-5 py-9"><b>{t('nothing_here')}</b> {t('nothing_here_help')}</p>{/if}
{/if}
