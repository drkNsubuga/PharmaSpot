import { theme } from './theme.svelte.ts';

let audio: AudioContext | undefined;

/** One short tone for "added". Two low ones for "look at the screen". */
export function sound(kind: 'added' | 'look') {
	if (!theme.sounds) return;
	try {
		audio ??= new AudioContext();
		if (audio.state === 'suspended') void audio.resume();
		for (const [i, pitch] of (kind === 'added' ? [1320] : [330, 262]).entries()) {
			const [tone, volume] = [audio.createOscillator(), audio.createGain()];
			const start = audio.currentTime + i * 0.13;
			tone.frequency.value = pitch;
			volume.gain.setValueAtTime(0.0001, start);
			volume.gain.exponentialRampToValueAtTime(0.12, start + 0.008);
			volume.gain.exponentialRampToValueAtTime(0.0001, start + 0.09);
			tone.connect(volume).connect(audio.destination);
			tone.start(start);
			tone.stop(start + 0.1);
		}
	} catch {
		// A computer without speakers still sells.
	}
}
