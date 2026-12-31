const TAG = /^v(\d+)\.(\d+)\.(\d+)(?:-([a-z]+)\.(\d+))?$/;

/** "v2.0.0-alpha.3" → numbers that can be compared, or null for anything else. A finished version comes after its previews. */
function parts(tag: string): number[] | null {
	const m = TAG.exec(tag);
	const stage = m?.[4] ? ['alpha', 'beta', 'rc'].indexOf(m[4]) : 3;
	return m && stage >= 0 ? [+m[1], +m[2], +m[3], stage, +(m[5] ?? 0)] : null;
}
/** Above 0 when `a` is newer. */
export function compare(a: string, b: string): number {
	const [x, y] = [parts(a), parts(b)];
	if (!x || !y) return 0;
	const at = x.findIndex((n, i) => n !== y[i]);
	return at < 0 ? 0 : x[at] - y[at];
}

/** The newest version this shop should have. Only somebody who already uses a preview hears about previews. 1.x is another app. */
export function newest(mine: string, tags: string[]): string {
	const preview = mine.includes('-');
	return tags.filter((t) => parts(t) && !t.startsWith('v1.') && (preview || !t.includes('-'))).reduce((best, t) => (compare(t, best) > 0 ? t : best), mine);
}
