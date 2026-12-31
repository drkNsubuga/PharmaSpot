<script lang="ts" generics="T extends string | number | boolean">
	type Props = { label: string; options: [T, string][]; value: T | null; pick?: (v: T) => void; fill?: boolean; off?: T[] };
	let { label, options, value = $bindable(), pick, fill = false, off = [] }: Props = $props();
</script>

<div role="group" aria-label={label} class="flex gap-1.5 {fill ? '' : 'flex-wrap'}">
	{#each options as [v, text] (v)}
		<button
			type="button"
			aria-pressed={v === value}
			disabled={off.includes(v)}
			onclick={() => {
				value = v;
				pick?.(v);
			}}
			class="min-h-11 rounded-xl border-[1.5px] font-semibold disabled:border-line disabled:text-muted {fill ? 'min-w-0 flex-1 px-1.5 text-[0.9375rem]' : 'px-3.5'} {v === value ? 'border-brand bg-soft text-brand' : 'border-edge'}">{text}</button
		>
	{/each}
</div>
