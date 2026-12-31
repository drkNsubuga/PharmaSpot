import { goto } from '$app/navigation';
import type { PastMark } from '../../bindings/PastMark.ts';
import type { PastPage } from '../../bindings/PastPage.ts';
import { asOwner } from '../../owner.svelte.ts';
import { attempt, problem } from '../../problem.svelte.ts';
import { t } from '../../text.svelte.ts';

/** Asks for the PIN when it is needed. Null after a refusal, or when the person goes back. */
export const asked = <T,>(act: () => Promise<T>): Promise<T | null> => attempt(() => asOwner(t('why_past'), act));

/** Without the PIN there is nothing to see here. */
export const leaveIfRefused = () => !problem.text && goto('/more');

/** A long list that comes in pages. */
export class Pages<T> {
	rows = $state<T[]>([]);
	next = $state<PastMark | null>(null);
	/** False until the first answer, so nobody reads "nothing" too early. */
	ready = $state(false);
	#ask: (after: PastMark | null) => Promise<PastPage<T>>;
	/** A newer question makes older answers worthless. */
	#turn = 0;
	#busy = false;

	constructor(ask: (after: PastMark | null) => Promise<PastPage<T>>) {
		this.#ask = ask;
	}

	async start() {
		const turn = ++this.#turn;
		[this.rows, this.next, this.ready, this.#busy] = [[], null, false, false];
		const page = await asked(() => this.#ask(null));
		if (turn !== this.#turn) return;
		if (!page) return leaveIfRefused();
		[this.rows, this.next, this.ready] = [page.rows, page.next, true];
	}

	/** Pressed twice, it still adds each row once. */
	async more() {
		if (this.#busy || !this.next) return;
		this.#busy = true;
		const turn = this.#turn;
		const page = await asked(() => this.#ask(this.next));
		if (turn !== this.#turn) return;
		this.#busy = false;
		if (page) [this.rows, this.next] = [[...this.rows, ...page.rows], page.next];
	}
}
