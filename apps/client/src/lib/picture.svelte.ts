import { SvelteMap } from 'svelte/reactivity';
import { call } from './core.ts';

/** Enough for the largest place it is shown, and about 15 KB. */
const LONGEST = 320;

/** Any picture file → a small JPEG in base64. Null when it is not a picture. */
export async function small(file: Blob): Promise<string | null> {
	const full = await createImageBitmap(file).catch(() => null);
	if (!full?.width || !full.height) return null;
	const scale = Math.min(1, LONGEST / Math.max(full.width, full.height));
	const canvas = document.createElement('canvas');
	[canvas.width, canvas.height] = [Math.max(1, Math.round(full.width * scale)), Math.max(1, Math.round(full.height * scale))];
	const pen = canvas.getContext('2d')!;
	pen.fillStyle = 'white'; // JPEG has no transparent parts
	pen.fillRect(0, 0, canvas.width, canvas.height);
	pen.imageSmoothingQuality = 'high';
	pen.drawImage(full, 0, 0, canvas.width, canvas.height);
	full.close();
	return canvas.toDataURL('image/jpeg', 0.82).split(',')[1];
}

/** Pictures on the screen, by product and version. A changed picture has a new version, so nothing old is ever shown. */
const loaded = new SvelteMap<string, string>();
const asked = new Set<string>();
let waiting: { id: string; key: string }[] = [];

export function picture(p: { id: string; picture: number }): string | undefined {
	return p.picture ? loaded.get(`${p.id} ${p.picture}`) : undefined;
}

/** Asks for all pictures of a page in one go. */
export function wantPicture(p: { id: string; picture: number }) {
	const key = `${p.id} ${p.picture}`;
	if (!p.picture || asked.has(key)) return;
	asked.add(key);
	waiting.push({ id: p.id, key });
	if (waiting.length > 1) return;
	setTimeout(async () => {
		const now = waiting;
		waiting = [];
		const found = await call('pictures', { ids: now.map((w) => w.id) }).catch(() => ({}) as Record<string, string>);
		for (const { id, key } of now) if (found[id]) loaded.set(key, found[id]);
	});
}
