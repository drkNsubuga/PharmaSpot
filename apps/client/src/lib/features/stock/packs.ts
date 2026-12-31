import type { Product } from '../../bindings/Product.ts';
import { unitLow } from '../../units.ts';
import { ltr, t } from '../../text.svelte.ts';

/** 896 capsules in strips of 10 → "89 × strip + 6 × capsule". People count packs, not tablets. */
export function packs(p: Pick<Product, 'units'>, qty: number): string {
	const pack = p.units.length > 1 ? p.units[1] : null;
	const n = Math.abs(qty);
	const parts = [
		pack && n >= pack.size ? `${Math.floor(n / pack.size).toLocaleString('en-US')} × ${unitLow(pack.name)}` : '',
		!pack || n % pack.size || n === 0 ? `${(pack ? n % pack.size : n).toLocaleString('en-US')} × ${unitLow(p.units[0].name)}` : ''
	].filter(Boolean);
	return qty < 0 ? t('below_zero', { amount: parts.join(' + ') }) : ltr(parts.join(' + '));
}
