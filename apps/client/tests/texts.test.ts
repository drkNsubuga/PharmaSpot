/** Every language is complete, and no number or name can get lost in a translation. */
import { readFileSync } from 'node:fs';
import { test, expect } from '@playwright/test';

const read = (l: string): Record<string, string> => JSON.parse(readFileSync(new URL(`../src/lib/texts/${l}.json`, import.meta.url), 'utf8'));
const en = read('en');
const FORM = /_(zero|one|two|few|many|other)$/;
const gaps = (s: string) => [...new Set(s.match(/\{\w+\}/g) ?? [])].sort();
/** Names and codes that are the same everywhere. */
const SAME = ['tax_number_hint', 'logo', 'mobile_money', 'total', 'nav_stock', 'exact', 'unit_tube', 'unit_sachet', 'form_injection', 'form_sachet', 'form', 'vat'];

for (const l of ['sw', 'fr', 'ar'])
	test(`${l} is complete`, () => {
		const other = read(l);
		// "alert_soon_zero" is a text of its own; other plural forms are optional.
		const needed = Object.keys(en).filter((k) => !FORM.test(k) || k === 'alert_soon_zero');
		expect(needed.filter((k) => !other[k]?.trim()), 'missing').toEqual([]);
		expect(Object.keys(other).filter((k) => !(k in en) && !(FORM.test(k) && k.replace(FORM, '') in en)), 'unknown').toEqual([]);
		const wrong = Object.keys(other).filter((k) => {
			const [want, have] = [gaps(en[k.replace(FORM, '')] ?? en[k]), gaps(other[k])];
			return k in en && !FORM.test(k) ? String(want) !== String(have) : have.some((g) => !want.includes(g) && !gaps(en[k] ?? '').includes(g));
		});
		expect(wrong, 'a {gap} is missing or misspelt').toEqual([]);
		expect(Object.keys(other).filter((k) => other[k] === en[k] && !SAME.includes(k)), 'not translated').toEqual([]);
	});
