<script lang="ts">
    import ListEdit from "$lib/ListEdit.svelte";
    import Sankey from "$lib/Sankey.svelte";
    import { toSankey, toNull, toEditList } from "$lib/convert";
    import * as d3 from "d3";

    let test = $state(2);

    const budgetFlat = $derived({
        incomes: [
            { path: ["CSN bidrag"], value: 5000 },
            { path: ["CSN lån"], value: 8000 },
            { path: ["Lön"], value: 8000 },
        ],
        expenses: [
            { path: ["Boende", "Person 1"], value: 3250 },
            { path: ["Boende", `Person ${test}`], value: 3250 },
            { path: ["Mat"], value: 4000 },
        ],
    });
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="width: min(90vw, 90ch);">
        <Sankey
            links={toSankey(
                toNull(budgetFlat.incomes),
                toNull(budgetFlat.expenses),
            )}
            align="center"
            linkColor="source-target"
            format={(
                (f) => (d) =>
                    `${f(d)} sek`
            )(d3.format(",.1~f"))}
            width={800}
            height={600}
            fontSize={20}
        />
        <ListEdit entries={toEditList(toNull(budgetFlat.expenses))} repeatInterval="monthly" />
        <button onclick={() => (test += 1)}>Click me</button>
    </div>
</div>
