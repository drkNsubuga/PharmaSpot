import ar from './texts/ar.json';
import en from './texts/en.json';
import fr from './texts/fr.json';
import sw from './texts/sw.json';
import type { Error as CoreError } from './bindings/Error.ts';

/** English is complete. Other languages fall back to it word by word. */
export type Key = keyof typeof en;
/** Other languages may add plural forms that English does not have, such as "items_few". */
type Texts = Partial<Record<string, string>>;

export const LANGUAGES: Record<string, { name: string; dir: 'ltr' | 'rtl'; texts: Texts; checked?: boolean }> = {
	en: { name: 'English', dir: 'ltr', texts: en, checked: true },
	// Set `checked` when a native speaker who knows a pharmacy has read all texts.
	sw: { name: 'Kiswahili', dir: 'ltr', texts: sw },
	fr: { name: 'Français', dir: 'ltr', texts: fr },
	ar: { name: 'العربية', dir: 'rtl', texts: ar }
};

/** Made-up languages that show, before translators start, where long or mirrored text breaks a screen. */
const pad = (s: string) => `[${s} ${'~'.repeat(Math.ceil(s.length * 0.4))}]`;
const all = (change: (s: string) => string): Texts =>
	Object.fromEntries(Object.entries(en).map(([k, v]) => [k, change(v)]));
LANGUAGES['x-long'] = { name: '', dir: 'ltr', texts: all(pad) };
LANGUAGES['x-rtl'] = { name: '', dir: 'rtl', texts: all((s) => `\u200f${s}`) };

let language = $state('en');

export const current = () => language;
/** For dates and country names. Digits stay 0 to 9 everywhere, as on boxes, notes and scanners. */
export const locale = () => (({ en: 'en-GB', ar: 'ar-u-nu-latn' }) as Record<string, string>)[language] ?? (language.startsWith('x-') ? 'en-GB' : language);

export function setLanguage(code: string) {
	language = code in LANGUAGES ? code : 'en';
	document.documentElement.lang = language;
	document.documentElement.dir = LANGUAGES[language].dir;
}

/** With a `count`, "key_one" or, in Arabic, "key_few" is used when it exists. */
export function t(key: Key, values: Record<string, string | number> = {}): string {
	const { texts } = LANGUAGES[language];
	const form = 'count' in values ? new Intl.PluralRules(language.startsWith('x-') ? 'en' : language).select(Number(values.count)) : '';
	const text = texts[`${key}_${form}`] ?? texts[key] ?? en[key];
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
