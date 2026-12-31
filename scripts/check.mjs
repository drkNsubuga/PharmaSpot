// Runs every check and prints only what failed.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const client = `${root}apps/client`;

function run(name, command, cwd) {
	const start = Date.now();
	return new Promise((done) => {
		let out = '';
		const p = spawn(command, { cwd, shell: true });
		p.stdout.on('data', (d) => (out += d));
		p.stderr.on('data', (d) => (out += d));
		p.on('close', (code) => {
			console.log(`${code ? 'FAILED' : 'ok'}  ${name}  ${Math.round((Date.now() - start) / 1000)} s`);
			if (code) console.log(out.replace(/^\[\d+\/\d+\].*\n/gm, ''));
			done(code === 0);
		});
	});
}

const core = async () => (await run('format', 'cargo fmt --check', root)) && run('core rules', 'cargo test -q -p pharmaspot-core', root);
const screens = async () => (await run('types', 'npm run types', client)) && run('web build', 'npm run build', client);
const ready = await Promise.all([core(), screens()]);
const passed = ready.every(Boolean) && (await run('style', 'cargo clippy -q --workspace --all-targets -- -D warnings', root)) && (await run('test server', 'cargo build -q -p pharmaspot-devserver', root)) && (await run('screens', 'npx playwright test', client));
process.exit(passed ? 0 : 1);
