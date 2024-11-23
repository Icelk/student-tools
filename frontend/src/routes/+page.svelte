<script lang="ts">
    import Sankey from "$lib/Sankey.svelte";
    import * as d3 from "d3"

    let test = $state(2);

    const budget = $derived([
        {
            source: "CSN bidrag",
            target: "",
            value: 5000,
        },
        {
            source: "CSN lån",
            target: "",
            value: 8000,
        },
        {
            source: "Lön",
            target: "",
            value: 8000,
        },
        {
            source: "",
            target: "Boende",
            value: 6500,
        },
        {
            source: "Boende",
            target: "Person 1",
            value: 3250,
        },
        {
            source: "Boende",
            target: `Person ${test}`,
            value: 3250,
        },
        {
            source: "",
            target: "Mat",
            value: 4000,
        },
    ]);
</script>

<h1>Welcome to SvelteKit</h1>
<p>
    Visit <a href="https://svelte.dev/docs/kit">svelte.dev/docs/kit</a> to read the
    documentation
</p>

<Sankey
    links={budget}
    align="center"
    linkColor="source-target"
    format={(
        (f) => (d) =>
            `${f(d)} sek`
    )(d3.format(",.1~f"))}
    width={800}
    height={500}
/>

<button onclick={() => (test += 1)}>Click me</button>
