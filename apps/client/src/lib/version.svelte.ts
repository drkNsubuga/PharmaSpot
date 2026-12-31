import { isDesktop } from './core.ts';
import { compare, newest } from './versions.ts';

export const HOME = 'https://github.com/drkNsubuga/PharmaSpot';
export const MANUAL = 'https://drknsubuga.github.io/PharmaSpot/';
/** By number, so it keeps working when the project moves. The same address stands in the rules of tauri.conf.json. */
const RELEASES = 'https://api.github.com/repositories/570070511/releases?per_page=50';
const DAY = 86_400_000;

class Version {
	/** Such as "2.0.0". The core knows it. */
	mine = $state('');
	found = $state(localStorage.getItem('version') ?? '');
	state = $state<'' | 'looking' | 'offline' | 'done'>('');
	automatic = $state(localStorage.getItem('look_for_versions') !== 'off');

	/** The version to get, without the "v". Empty when there is nothing newer. */
	get next() {
		return this.mine && compare(this.found, `v${this.mine}`) > 0 ? this.found.slice(1) : '';
	}
	get address() {
		return `${HOME}/releases/tag/${this.found}`;
	}

	/** Asks GitHub for the public list of versions. Nothing about the shop is sent. */
	async look() {
		this.state = 'looking';
		try {
			const reply = await fetch(RELEASES, { referrerPolicy: 'no-referrer', credentials: 'omit', signal: AbortSignal.timeout(15_000) });
			if (!reply.ok) throw reply.status;
			const list = (await reply.json()) as { tag_name: string }[];
			this.found = newest(`v${this.mine}`, list.map((r) => String(r.tag_name)));
			localStorage.setItem('version', this.found);
			localStorage.setItem('version_at', String(Date.now()));
			this.state = 'done';
		} catch {
			this.state = 'offline'; // a shop without internet is normal
		}
	}
	/** Called every few minutes. Looks once a day, only in the installed app, and only when the shop wants it. */
	async lookIfDue() {
		if (!this.automatic || !isDesktop() || !navigator.onLine || !this.mine) return;
		if (Math.abs(Date.now() - Number(localStorage.getItem('version_at') ?? 0)) > DAY) await this.look();
	}
	setAutomatic(on: boolean) {
		this.automatic = on;
		localStorage.setItem('look_for_versions', on ? 'on' : 'off');
	}
}
export const version = new Version();
