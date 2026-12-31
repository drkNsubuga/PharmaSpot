/**
 * Work that is not finished yet: a half-counted delivery or shelf, a new product. It stays on this computer when
 * somebody opens another page to serve a customer, and when the power goes off. Like the open sale.
 */
const KEY = 'unfinished ';

export function unfinished<T>(what: string): T | null {
	try {
		return JSON.parse(localStorage.getItem(KEY + what) ?? 'null') as T | null;
	} catch {
		return null;
	}
}
/** `null` when the work is done or given up. */
export function keepUnfinished(what: string, work: unknown) {
	try {
		if (work === null) localStorage.removeItem(KEY + what);
		else localStorage.setItem(KEY + what, JSON.stringify(work));
	} catch {
		// Full: the form still works, it is only not kept.
	}
}
/** After restoring a copy, it may be about products that this copy does not know. */
export function forgetUnfinished() {
	for (const key of Object.keys(localStorage)) if (key.startsWith(KEY)) localStorage.removeItem(key);
}
