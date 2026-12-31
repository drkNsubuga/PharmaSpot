/** Choices for this computer only. They are not part of the shop, and need no PIN. */
type Look = 'auto' | 'light' | 'dark';
const system = matchMedia('(prefers-color-scheme: dark)');

class Theme {
	look = $state<Look>((localStorage.getItem('look') as Look | null) ?? 'auto');
	dark = $state(false);
	sounds = $state(localStorage.getItem('sounds') !== 'off');

	constructor() {
		this.show();
		system.addEventListener('change', () => this.show());
	}
	show() {
		this.dark = this.look === 'dark' || (this.look === 'auto' && system.matches);
		document.documentElement.dataset.look = this.dark ? 'dark' : 'light';
	}
	setLook(look: Look) {
		this.look = look;
		localStorage.setItem('look', look);
		this.show();
	}
	setSounds(on: boolean) {
		this.sounds = on;
		localStorage.setItem('sounds', on ? 'on' : 'off');
	}
}
export const theme = new Theme();
