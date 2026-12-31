<script lang="ts">
	import { untrack } from 'svelte';
	import type { Batch } from '../../bindings/Batch.ts';
	import { call } from '../../core.ts';
	import { tidyMonth } from '../delivery/expiry.ts';
	import { ownerDid } from '../../owner.svelte.ts';
	import { ltr, t } from '../../text.svelte.ts';
	import Button from '../../ui/Button.svelte';
	import FieldError from '../../ui/FieldError.svelte';

	let { batch, done, close }: { batch: Batch; done: () => void; close: () => void } = $props();
	let code = $state(untrack(() => batch.code));
	let expires = $state(untrack(() => batch.expires.split('-').reverse().join('/')));
	let wrong = $state(false);

	function tidy() {
		const month = tidyMonth(expires);
		wrong = !!expires.trim() && !month;
		expires = month ?? expires;
	}
	async function save(e: SubmitEvent) {
		e.preventDefault();
		tidy();
		if (!wrong && (await ownerDid(t('why_batch'), () => call('batch_correct', { batch: batch.id, code, expires })))) done();
	}
</script>

<form onsubmit={save} class="note flex flex-col gap-3 bg-soft">
	<b>{t('batch_correct_title', { batch: batch.code ? ltr(batch.code) : t('batch_unknown') })}</b>
	<div class="flex flex-wrap gap-3">
		<!-- svelte-ignore a11y_autofocus -->
		<label class="flex min-w-0 grow basis-28 flex-col gap-1"><span class="text-sm font-semibold">{t('batch')}</span><input autofocus class="field bg-surface uppercase" bind:value={code} autocomplete="off" /></label>
		<label class="flex min-w-0 grow basis-28 flex-col gap-1"><span class="text-sm font-semibold">{t('expires')}</span><input class="field bg-surface" placeholder="06/2028" inputmode="numeric" bind:value={expires} oninput={() => (wrong = false)} onblur={tidy} aria-invalid={wrong} aria-describedby="batch-wrong" autocomplete="off" /></label>
	</div>
	<FieldError id="batch-wrong" text={wrong ? t('error_bad_expiry', { about: ltr(expires) }) : ''} />
	<p>{t('batch_correct_help')}</p>
	<div class="flex gap-2"><Button onclick={close}>{t('back')}</Button><Button kind="main" type="submit" class="flex-1" disabled={!code.trim() || !expires.trim() || wrong}>{t('save')}</Button></div>
</form>
