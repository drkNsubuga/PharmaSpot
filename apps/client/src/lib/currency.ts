/** The official currency of every country, as its three-letter code (ISO 4217). The names come from the computer. */
const USED_IN: Record<string, string> = {
	AED: 'AE', AFN: 'AF', ALL: 'AL', AMD: 'AM', AOA: 'AO', ARS: 'AR', AUD: 'AU KI NR TV', AWG: 'AW', AZN: 'AZ', BAM: 'BA', BBD: 'BB', BDT: 'BD', BHD: 'BH', BIF: 'BI', BMD: 'BM', BND: 'BN', BOB: 'BO', BRL: 'BR', BSD: 'BS', BTN: 'BT', BWP: 'BW', BYN: 'BY', BZD: 'BZ',
	CAD: 'CA', CDF: 'CD', CHF: 'CH LI', CLP: 'CL', CNY: 'CN', COP: 'CO', CRC: 'CR', CUP: 'CU', CVE: 'CV', CZK: 'CZ', DJF: 'DJ', DKK: 'DK FO GL', DOP: 'DO', DZD: 'DZ', EGP: 'EG', ERN: 'ER', ETB: 'ET',
	EUR: 'AD AT BE BG CY DE EE ES FI FR GF GP GR HR IE IT LT LU LV MC ME MQ MT NL PT RE SI SK SM VA XK YT', FJD: 'FJ', GBP: 'GB', GEL: 'GE', GHS: 'GH', GMD: 'GM', GNF: 'GN', GTQ: 'GT', GYD: 'GY', HKD: 'HK', HNL: 'HN', HTG: 'HT', HUF: 'HU', IDR: 'ID', ILS: 'IL PS', INR: 'IN', IQD: 'IQ', IRR: 'IR', ISK: 'IS',
	JMD: 'JM', JOD: 'JO', JPY: 'JP', KES: 'KE', KGS: 'KG', KHR: 'KH', KMF: 'KM', KPW: 'KP', KRW: 'KR', KWD: 'KW', KZT: 'KZ', LAK: 'LA', LBP: 'LB', LKR: 'LK', LRD: 'LR', LSL: 'LS', LYD: 'LY', MAD: 'EH MA', MDL: 'MD', MGA: 'MG', MKD: 'MK', MMK: 'MM', MNT: 'MN', MOP: 'MO', MRU: 'MR', MUR: 'MU', MVR: 'MV', MWK: 'MW', MXN: 'MX', MYR: 'MY', MZN: 'MZ',
	NAD: 'NA', NGN: 'NG', NIO: 'NI', NOK: 'NO', NPR: 'NP', NZD: 'NZ', OMR: 'OM', PAB: 'PA', PEN: 'PE', PGK: 'PG', PHP: 'PH', PKR: 'PK', PLN: 'PL', PYG: 'PY', QAR: 'QA', RON: 'RO', RSD: 'RS', RUB: 'RU', RWF: 'RW', SAR: 'SA', SBD: 'SB', SCR: 'SC', SDG: 'SD', SEK: 'SE', SGD: 'SG', SLE: 'SL', SOS: 'SO', SRD: 'SR', SSP: 'SS', STN: 'ST', SYP: 'SY', SZL: 'SZ',
	THB: 'TH', TJS: 'TJ', TMT: 'TM', TND: 'TN', TOP: 'TO', TRY: 'TR', TTD: 'TT', TWD: 'TW', TZS: 'TZ', UAH: 'UA', UGX: 'UG', USD: 'EC FM MH PR PW SV TL US', UYU: 'UY', UZS: 'UZ', VES: 'VE', VND: 'VN', VUV: 'VU', WST: 'WS', XAF: 'CF CG CM GA GQ TD', XCD: 'AG DM GD KN LC VC', XCG: 'CW SX', XOF: 'BF BJ CI GW ML NE SN TG', XPF: 'NC PF', YER: 'YE', ZAR: 'ZA', ZMW: 'ZM', ZWG: 'ZW'
};
export const CURRENCIES = Object.keys(USED_IN);

/** Country → currency code. */
export const CURRENCY_OF: Record<string, string> = Object.fromEntries(Object.entries(USED_IN).flatMap(([code, lands]) => lands.split(' ').map((land) => [land, code])));

/** Where the smallest coin is gone in practice, prices have no decimals, whatever the standard says. */
const WHOLE = 'BIF CDF CLP COP DJF GNF IDR IQD IRR ISK JPY KHR KMF KPW KRW LAK LBP MGA MMK MNT PYG RWF SOS SSP SYP TZS UGX UZS VND VUV XAF XOF XPF YER'.split(' ');
const THREE = 'BHD JOD KWD LYD OMR TND'.split(' ');
export const decimalsOf = (code: string) => (WHOLE.includes(code) ? 0 : THREE.includes(code) ? 3 : 2);

/** Notes and coins in main units, largest first. */
export const NOTES: Record<string, number[]> = {
	UGX: [50000, 20000, 10000, 5000, 2000, 1000, 500, 200, 100],
	KES: [1000, 500, 200, 100, 50, 40, 20, 10, 5, 1],
	TZS: [10000, 5000, 2000, 1000, 500, 200, 100, 50],
	RWF: [5000, 2000, 1000, 500, 100, 50, 20, 10]
};
