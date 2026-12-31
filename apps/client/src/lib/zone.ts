/** The time zones of a country, as the computer knows them. Empty on a computer that is too old to know. */
export function zonesOf(country: string): string[] {
	try {
		const land = new Intl.Locale('und', { region: country }) as Intl.Locale & { getTimeZones?: () => string[]; timeZones?: string[] };
		return land.getTimeZones?.() ?? land.timeZones ?? [];
	} catch {
		return [];
	}
}
/** `now` when it belongs to the country, otherwise the first one of the country. */
export function zoneFor(country: string, now = Intl.DateTimeFormat().resolvedOptions().timeZone): string {
	const all = zonesOf(country);
	return !all.length || all.includes(now) ? now : all[0];
}
