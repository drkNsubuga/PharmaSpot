<!-- One choice in a track. The chosen part is raised, so it shows without colour too. -->
<script lang="ts" generics="T extends string | number | boolean">
	type Props = { label: string; options: [T, string][]; value: T | null; pick?: (v: T) => void; fill?: boolean; off?: T[] };
	let { label, options, value = $bindable(), pick, fill = false, off = [] }: Props = $props();
</script>

<div role="group" aria-label={label} class="flex gap-0.5 rounded-xl bg-tint p-[3px] {fill ? '' : 'w-fit max-w-full flex-wrap'}">
	{#each options as [v, text] (v)}
		<button
			type="button"
			aria-pressed={v === value}
			disabled={off.includes(v)}
			onclick={() => {
				value = v;
				pick?.(v);
			}}
			class="min-h-10 rounded-[0.5625rem] disabled:opacity-50 {fill ? 'min-w-0 flex-1 px-1.5 text-[0.9375rem]' : 'min-w-11 px-3.5'} {v === value ? 'bg-raised font-bold text-brand shadow-sm dark:text-ink' : 'font-semibold text-muted'}">{text}</button
		>
	{/each}
</div>
