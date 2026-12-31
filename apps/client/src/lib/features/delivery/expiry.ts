/** "0628" and "06/28" become "06/2028". Null when it is not a month and year. */
export function tidyMonth(text: string): string | null {
	const m = /^(\d{1,2})\s*[/.-]?\s*(\d{2}|\d{4})$/.exec(text.trim());
	if (!m || Number(m[1]) < 1 || Number(m[1]) > 12) return null;
	return `${m[1].padStart(2, '0')}/${m[2].length === 2 ? '20' : ''}${m[2]}`;
}
