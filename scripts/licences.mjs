// Collects the licence of every part inside the installers, for the page Licences in the app.
// `npm run build` calls it, so the list always fits the version. It stops when a part has no licence we can show.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const modules = join(root, 'apps/client/node_modules');
/** What we build for. Other systems need parts that we never ship. */
const TARGETS = ['x86_64-pc-windows-msvc', 'x86_64-apple-darwin', 'aarch64-apple-darwin', 'x86_64-unknown-linux-gnu'];
/** The parts of these end up in the screens. Everything else in package.json is a tool. */
const SCREENS = ['svelte', '@sveltejs/kit', 'devalue', 'esm-env', 'clsx', 'tailwindcss', '@tauri-apps/api'];

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

/** Many parts let people choose. This says which licence the shown text is. */
function kind(text) {
	const known = [[/GNU AFFERO/i, 'AGPL-3.0'], [/Permission is hereby granted, free of charge/i, 'MIT'], [/Apache License\s+Version 2/i, 'Apache-2.0'], [/Mozilla Public License/i, 'MPL-2.0']];
	const found = known.filter(([words]) => words.test(text)).map(([, name]) => name);
	return found.length === 1 ? found[0] : undefined;
}

/** The same text with other line breaks is one text. */
const groups = new Map();
function add(name, licence, text) {
	const key = text.replace(/\s+/g, ' ').trim();
	if (!groups.has(key)) groups.set(key, { names: [], licence: kind(text) ?? licence, text: text.replace(/\r\n/g, '\n').trim() });
	const { names } = groups.get(key);
	if (!names.includes(name)) names.push(name);
}

/** All licence files of a part. Where people may choose, MIT is enough. */
function texts(folder, licence) {
	if (!existsSync(folder)) return [];
	const files = readdirSync(folder).filter((f) => /^(licen[sc]e|copying|copyright|unlicense|notice)/i.test(f) && /^[^.]+(\.(md|txt|mit|apache|apache2|apache-2\.0|\d.*))?$/i.test(f));
	const mit = files.filter((f) => /mit/i.test(f));
	const choice = /\bOR\b|\//.test(licence) && !/\bAND\b/.test(licence);
	return (choice && mit.length ? mit : files).map((f) => { try { return readFileSync(join(folder, f), 'utf8'); } catch { return ''; } }).filter((t) => t.trim().length > 60);
}

add('PharmaSpot', 'AGPL-3.0', `Copyright © 2026 Patterns Digital Limited and contributors\n\n${readFileSync(join(root, 'LICENSE'), 'utf8')}`);

const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', ...TARGETS.flatMap((t) => ['--filter-platform', t])], { cwd: root, maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'] }));
const part = new Map(meta.packages.map((p) => [p.id, p]));
const uses = new Map(meta.resolve.nodes.map((n) => [n.id, n.deps]));
const shipped = new Set();
(function follow(id) {
	if (shipped.has(id)) return;
	shipped.add(id);
	for (const d of uses.get(id)) if (d.dep_kinds.some((k) => k.kind === null)) follow(d.pkg);
})(meta.packages.find((p) => p.name === 'pharmaspot').id);

const parts = [...shipped].map((id) => part.get(id)).filter((p) => p.source).sort((a, b) => a.name.localeCompare(b.name));
const without = [];
/** Licences without a name in the text, to use for a part that forgot its file. */
const standard = {};
for (const p of parts) {
	const found = texts(dirname(p.manifest_path), p.license ?? '');
	for (const text of found) add(p.name, p.license, text);
	if (found.length === 1) standard[p.license] ??= found[0];
	if (!found.length) without.push(p);
}
const unknown = [];
for (const p of without) {
	const who = p.authors.map((a) => a.replace(/ *<.*>/, '')).join(', ') || `the authors of ${p.name}, ${p.repository}`;
	if (/\bMIT\b/.test(p.license)) add(p.name, 'MIT', `Copyright (c) ${who}\n\n${MIT}`);
	else if (standard[p.license]) add(p.name, p.license, `${p.name}: Copyright (c) ${who}\n\n${standard[p.license]}`);
	else unknown.push(`${p.name} (${p.license})`);
}
for (const name of SCREENS) {
	const folder = join(modules, name);
	if (!existsSync(folder)) continue; // not every version of Svelte needs all of them
	const { license } = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'));
	const found = texts(folder, `${license} OR`);
	for (const text of found) add(name, license, text);
	if (!found.length && license === 'MIT') add(name, 'MIT', `Copyright (c) the authors of ${name}\n\n${MIT}`);
	else if (!found.length) unknown.push(`${name} (${license})`);
}
add('Rust standard library', 'MIT', `Copyright (c) The Rust Project Contributors\n\n${MIT}`);
add('Microsoft WebView2 loader (Windows)', 'BSD-3-Clause', readFileSync(join(root, 'scripts/licences/webview2.txt'), 'utf8'));
add('SQLite', 'Public domain', 'All of the code and documentation in SQLite has been dedicated to the public domain by the authors. https://sqlite.org/copyright.html');

if (unknown.length) {
	console.error(`No licence text for: ${unknown.join(', ')}`);
	process.exit(1);
}
const [own, ...others] = [...groups.values()];
const list = [own, ...others.sort((a, b) => b.names.length - a.names.length || a.names[0].localeCompare(b.names[0]))];
writeFileSync(join(root, 'apps/client/static/licences.json'), JSON.stringify(list));
console.log(`licences of ${parts.length + SCREENS.length} parts, ${list.length} different texts`);
