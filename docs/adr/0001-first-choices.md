# Choices made while building the first version

| Choice | Instead of | Why |
|---|---|---|
| One command, `core(name, args)`, for the whole app | A Tauri command per action | The same door serves the desktop app and the browser tests, so tests use the real core and database |
| `ts-rs` for shared types | `tauri-specta` | Its Tauri 2 version is still a release candidate |
| A 30-line text module | Paraglide | Paraglide downloads its plugin from the internet while building. Ours also has made-up long and mirrored languages for layout tests |
| Own small components | shadcn-svelte | Ten components were enough. Add it if we need menus or date pickers |
| The PIN dialog opens when the core refuses | Screens deciding when to ask | A screen cannot forget to ask |
| Adding a product needs no PIN; changing one does | PIN for both | An unknown product must not stop a sale, but prices need protection |
| Stock found in a count without a batch goes into an unnamed batch | Guessing the batch | A guessed expiry date is dangerous |
