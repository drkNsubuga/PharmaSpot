import { call, isCoreError } from './core.ts';
import { attempt } from './problem.svelte.ts';

interface Question {
	why: string;
	answer: (ok: boolean) => void;
}

/** The open PIN question, if any. OwnerDialog.svelte shows it. */
export const pin = $state<{ question: Question | null }>({ question: null });

/**
 * Runs something only the owner may do. The core decides whether the PIN is needed;
 * this asks for it and tries again. Returns null when the person goes back.
 */
export async function asOwner<T>(why: string, act: () => Promise<T>): Promise<T | null> {
	try {
		return await act();
	} catch (e) {
		if (!isCoreError(e) || e.code !== 'owner_needed') throw e;
	}
	const ok = await new Promise<boolean>((answer) => (pin.question = { why, answer }));
	pin.question = null;
	return ok ? act() : null;
}

/** Like `asOwner`, for actions without an answer: true when it was done. */
export async function ownerDid(why: string, act: () => Promise<unknown> = () => call('owner_confirm', {})): Promise<boolean> {
	const done = await attempt(() => asOwner(why, async () => (await act(), true)));
	return done === true;
}

export const lockOwner = () => call('owner_lock', {});
