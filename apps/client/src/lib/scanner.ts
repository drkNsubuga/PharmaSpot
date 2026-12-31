/** Scanners type very fast and end with Enter. People do not. */
const FASTEST_PERSON_MS = 45;
const SHORTEST_CODE = 4;

/**
 * Catches a scan wherever the cursor is. If the scanner typed into a field,
 * for example a quantity, the field gets its old value back.
 */
export function onScan(use: (code: string) => void): () => void {
	let code = '';
	let last = 0;
	let field: HTMLInputElement | null = null;
	let before = '';

	function key(e: KeyboardEvent) {
		if (e.ctrlKey || e.altKey || e.metaKey) return;
		// After Enter a new scan starts, however fast it follows: the cursor may be in another field by then.
		if (!code || e.timeStamp - last > FASTEST_PERSON_MS) {
			code = '';
			field = e.target instanceof HTMLInputElement ? e.target : null;
			before = field?.value ?? '';
		}
		last = e.timeStamp;
		if (e.key.length === 1) {
			code += e.key;
		} else if (e.key === 'Enter' && code.length >= SHORTEST_CODE) {
			const scanned = code;
			code = '';
			if (document.querySelector('dialog[open]')) return;
			e.preventDefault();
			e.stopPropagation();
			if (field) {
				field.value = before;
				field.dispatchEvent(new InputEvent('input', { bubbles: true }));
			}
			use(scanned);
		}
	}
	window.addEventListener('keydown', key, true);
	return () => window.removeEventListener('keydown', key, true);
}
