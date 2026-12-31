import adapter from '@sveltejs/adapter-static';
import tailwindcss from '@tailwindcss/vite';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	clearScreen: false,
	server: { port: 5173, strictPort: true, proxy: { '/call': 'http://127.0.0.1:4173' } },
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},

			// One page that runs on the device; the desktop app and phones load it from disk.
			adapter: adapter({ fallback: 'index.html' }),
			// All pages in one small file, so changing page never waits.
			output: { bundleStrategy: 'single' }
		})
	]
});
