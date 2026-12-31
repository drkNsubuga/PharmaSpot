import en from './texts/en.json';
import type { Error as CoreError } from './bindings/Error.ts';

/** English is complete. Other languages fall back to it word by word. */
export type Key = keyof typeof en;
type Texts = Partial<Record<Key, string>>;

export const LANGUAGES: Record<string, { name: string; dir: 'ltr' | 'rtl'; texts: Texts }> = {
	en: { name: 'English', dir: 'ltr', texts: en }
};

/** Made-up languages that show, before translators start, where long or mirrored text breaks a screen. */
const pad = (s: string) => `[${s} ${'~'.repeat(Math.ceil(s.length * 0.4))}]`;
const all = (change: (s: string) => string): Texts =>
	Object.fromEntries(Object.entries(en).map(([k, v]) => [k, change(v)]));
LANGUAGES['x-long'] = { name: '', dir: 'ltr', texts: all(pad) };
LANGUAGES['x-rtl'] = { name: '', dir: 'rtl', texts: all((s) => `\u200f${s}`) };

let language = $state('en');

export function setLanguage(code: string) {
	language = code in LANGUAGES ? code : 'en';
	document.documentElement.lang = language;
	document.documentElement.dir = LANGUAGES[language].dir;
}

/** With a `count`, "key_one" or, in Arabic, "key_few" is used when it exists. */
export function t(key: Key, values: Record<string, string | number> = {}): string {
	const { texts } = LANGUAGES[language];
	const form = 'count' in values ? new Intl.PluralRules(language.startsWith('x-') ? 'en' : language).select(Number(values.count)) : '';
	const text = texts[`${key}_${form}` as Key] ?? texts[key] ?? en[key];
	return text.replace(/\{(\w+)\}/g, (_, name) => {
		if (!(name in values)) console.error(`Text "${key}" needs {${name}}`); // makes the screen tests fail
		return String(values[name] ?? '');
	});
}

export const expiresIn = (months: number) => (months ? t('alert_soon', { count: months }) : t('alert_soon_zero'));

/** Names, codes and amounts keep their direction inside Arabic text. */
const [START, END] = [String.fromCharCode(0x2066), String.fromCharCode(0x2069)];
export const ltr = (s: string | number) => `${START}${s}${END}`;

export function errorText(e: CoreError): string {
	const key = `error_${e.code}`;
	return key in en ? t(key as Key, { about: ltr(e.about) }) : t('error_other', { about: ltr(`${e.code} ${e.about}`) });
}
