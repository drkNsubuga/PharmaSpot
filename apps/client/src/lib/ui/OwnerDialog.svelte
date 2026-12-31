<script lang="ts">
	import { call, isCoreError } from '../core.ts';
	import { pin } from '../owner.svelte.ts';
	import { errorText, t } from '../text.svelte.ts';
	import Button from './Button.svelte';
	import RecoveryCode from './RecoveryCode.svelte';

	let dialog = $state<HTMLDialogElement>();
	let digits = $state('');
	let message = $state('');
	let locked = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	let forgot = $state(false);
	let code = $state('');
	let fresh = $state('');
	let newCode = $state('');

	$effect(() => {
		if (pin.question) {
			digits = message = code = fresh = newCode = '';
			locked = false; // the core knows whether the time is over
			forgot = false;
			dialog?.showModal();
		} else dialog?.close();
	});

	async function type(next: string) {
		digits = next.replace(/\D/g, '').slice(0, 4);
		if (digits.length < 4) return;
		const tried = digits;
		digits = '';
		try {
			await call('owner_unlock', { pin: tried });
			pin.question?.answer(true);
		} catch (e) {
			if (!isCoreError(e)) throw e;
			message = errorText(e);
			if (e.code !== 'pin_wait') return;
			// It opens again by itself when the time is over.
			locked = true;
			clearTimeout(timer);
			timer = setTimeout(() => ([locked, message] = [false, '']), Number(e.about) * 60_000);
		}
	}

	async function recover(e: SubmitEvent) {
		e.preventDefault();
		try {
			newCode = await call('owner_recover', { code, pin: fresh });
			locked = false;
		} catch (e) {
			if (!isCoreError(e)) throw e;
			message = errorText(e);
		}
	}
</script>

<dialog bind:this={dialog} oncancel={(e) => { e.preventDefault(); pin.question?.answer(false); }} aria-labelledby="pin-title" class="m-auto w-[min(22rem,calc(100vw-1.5rem))] rounded-3xl bg-surface p-6 text-ink backdrop:bg-[#081220]/50">
	{#if newCode}
		<div class="flex flex-col gap-4">
			<h2 id="pin-title">{t('recovery_new_title')}</h2>
			<RecoveryCode code={newCode} done={() => pin.question?.answer(true)} />
		</div>
	{:else if forgot}
		<form class="flex flex-col gap-4" onsubmit={recover}>
			<h2 id="pin-title">{t('pin_forgot')}</h2>
			<label class="flex flex-col gap-1"><span class="font-semibold">{t('recovery_code')}</span><input class="field uppercase" bind:value={code} autocomplete="off" /></label>
			<label class="flex flex-col gap-1"><span class="font-semibold">{t('pin_new')}</span><input class="field" type="password" inputmode="numeric" maxlength="4" bind:value={fresh} autocomplete="new-password" /></label>
			<div role="alert" class="font-semibold text-bad">{message}</div>
			<Button kind="main" type="submit" disabled={code.length < 12 || fresh.length < 4}>{t('pin_set')}</Button>
			<Button onclick={() => { forgot = false; message = ''; }}>{t('back')}</Button>
		</form>
	{:else}
		<div class="flex flex-col gap-4 text-center">
			<div><h2 id="pin-title">{t('pin_title')}</h2><p class="text-muted">{pin.question?.why}</p></div>
			<!-- svelte-ignore a11y_autofocus -->
			<input autofocus type="password" inputmode="numeric" autocomplete="off" aria-label={t('pin_label')} value={digits} disabled={locked} oninput={(e) => type(e.currentTarget.value)} class="field mx-auto h-15 w-48 text-center text-3xl tracking-[0.35em]" />
			<div role="alert" class="min-h-6 font-semibold text-bad">{message}</div>
			<!-- A number pad reads 1 2 3 from the left in every language. -->
			<div dir="ltr" class="grid grid-cols-3 gap-2.5">
				{#each '123456789 0⌫' as key (key)}
					{#if key === ' '}<span></span>{:else}
						<button type="button" disabled={locked} aria-label={key === '⌫' ? t('delete_digit') : key} onclick={() => type(key === '⌫' ? digits.slice(0, -1) : digits + key)} class="min-h-14 rounded-[0.875rem] border-[1.5px] border-edge text-[1.375rem] font-semibold disabled:text-muted">{key}</button>
					{/if}
				{/each}
			</div>
			<Button kind="quiet" onclick={() => { forgot = true; message = ''; }}>{t('pin_forgot')}</Button>
			<Button onclick={() => pin.question?.answer(false)}>{t('back')}</Button>
		</div>
	{/if}
</dialog>
