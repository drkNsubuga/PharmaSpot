/** Code 39: nine bars and gaps for each letter, three of them wide. Every scanner reads it. */
const LETTERS: Record<string, string> = {
	'0': 'nnnwwnwnn', '1': 'wnnwnnnnw', '2': 'nnwwnnnnw', '3': 'wnwwnnnnn', '4': 'nnnwwnnnw', '5': 'wnnwwnnnn', '6': 'nnwwwnnnn', '7': 'nnnwnnwnw', '8': 'wnnwnnwnn', '9': 'nnwwnnwnn',
	A: 'wnnnnwnnw', B: 'nnwnnwnnw', C: 'wnwnnwnnn', D: 'nnnnwwnnw', E: 'wnnnwwnnn', F: 'nnwnwwnnn', G: 'nnnnnwwnw', H: 'wnnnnwwnn', I: 'nnwnnwwnn', J: 'nnnnwwwnn', K: 'wnnnnnnww', L: 'nnwnnnnww', M: 'wnwnnnnwn',
	N: 'nnnnwnnww', O: 'wnnnwnnwn', P: 'nnwnwnnwn', Q: 'nnnnnnwww', R: 'wnnnnnwwn', S: 'nnwnnnwwn', T: 'nnnnwnwwn', U: 'wwnnnnnnw', V: 'nwwnnnnnw', W: 'wwwnnnnnn', X: 'nwnnwnnnw', Y: 'wwnnwnnnn', Z: 'nwwnwnnnn',
	'-': 'nwnnnnwnw', '.': 'wwnnnnwnn', '*': 'nwnnwnwnn'
};

/** An SVG path of the bars, one unit high, and its width. Null when a letter cannot be written. */
export function code39(text: string): { path: string; width: number } | null {
	let [x, path] = [0, ''];
	for (const letter of `*${text.toUpperCase()}*`) {
		const pattern = LETTERS[letter];
		if (!pattern) return null;
		for (const [i, size] of [...pattern].entries()) {
			const width = size === 'w' ? 3 : 1;
			if (i % 2 === 0) path += `M${x} 0h${width}v1h-${width}z`;
			x += width;
		}
		x += 1;
	}
	return { path, width: x - 1 };
}
