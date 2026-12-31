import { isCoreError } from './core.ts';
import { errorText, t } from './text.svelte.ts';

/** What went wrong last, in the user's words. Page.svelte shows it. */
export const problem = $state({ text: '' });

/** Runs an action. A refusal becomes a sentence on the page; returns null then. */
export async function attempt<T>(act: () => Promise<T>): Promise<T | null> {
	try {
		const result = await act();
		problem.text = '';
		return result;
	} catch (e) {
		problem.text = isCoreError(e) ? errorText(e) : t('error_other', { about: String(e) });
		return null;
	}
}
