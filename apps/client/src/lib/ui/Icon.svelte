<script module lang="ts">
	const paths = {
		sell: 'M4 5h2l2 10h9l2-7H7M9.5 19v.1M16.5 19v.1',
		stock: 'm12 3 8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9',
		purchases: 'M3 7h11v9H3zM14 10h4l3 3v3h-7M7 19v.1M17 19v.1',
		reports: 'M5 20v-9M12 20V4M19 20v-6',
		more: 'M4 12h2M11 12h2M18 12h2',
		search: 'M11 4.5a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13M16 16l4 4',
		scan: 'M4 8V5h3M17 5h3v3M20 16v3h-3M7 19H4v-3M8 9v6M12 9v6M16 9v6',
		warn: 'M12 4 21 19.5H3zM12 10v4.5M12 17v.1',
		stop: 'M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17M6 6l12 12',
		tick: 'm5 12 5 5 9-10',
		receipt: 'M6 3h12v18l-3-2-3 2-3-2-3 2zM9 8h6M9 12h6',
		cash: 'M3 6h18v12H3zM12 9a3 3 0 1 0 0 6a3 3 0 0 0 0-6',
		drawer: 'M8 4v12M4.5 12.5 8 16l3.5-3.5M16 20V8M12.5 11.5 16 8l3.5 3.5',
		count: 'M5 4h14v16H5zM9 9l1.5 1.5L13 8M9 15h6',
		history: 'M4 5v4h4M4.6 9a8 8 0 1 1-.6 4M12 8v4.5l3 1.8',
		backup: 'M12 4v10M8 10l4 4 4-4M4 16v4h16v-4',
		sheet: 'M4 5h16v14H4zM4 10h16M4 14.5h16M10 5v14',
		help: 'M12 3.5a8.5 8.5 0 1 0 0 17a8.5 8.5 0 0 0 0-17M9.6 9.6a2.4 2.4 0 1 1 3.4 2.2c-.7.4-1 .9-1 1.7M12 16.4v.1',
		settings: 'M4 7h9M17 7h3M15 5v4M4 17h3M11 17h9M9 15v4'
	};
	export type IconName = keyof typeof paths;
</script>

<script lang="ts">
	let { name, small = false }: { name: IconName; small?: boolean } = $props();
</script>

<svg viewBox="0 0 24 24" aria-hidden="true" class="{small ? 'size-[0.95rem] stroke-[2.4]' : 'size-[1.4rem] stroke-[1.9]'} shrink-0 fill-none stroke-current [stroke-linecap:round] [stroke-linejoin:round]"><path d={paths[name]} /></svg>
