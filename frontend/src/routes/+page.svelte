<script lang="ts">
    import ListEdit from "$lib/ListEdit.svelte";
    import Sankey from "$lib/Sankey.svelte";
    import { toSankey, toNull, toEditList } from "$lib/convert";
    import * as d3 from "d3";

    type Entry = {
        path: string[];
        value: number;
        repeat?: boolean;
        mutual?: boolean;
    };

    let budgetFlat = $state({
        incomes: [
            { path: ["CSN bidrag"], value: 5000 },
            { path: ["CSN lån"], value: 8000 },
            { path: ["Lön"], value: 8000 },
        ],
        expenses: [
            { path: ["Boende", "Person 1"], value: 3250 },
            { path: ["Boende", `Person 2`], value: 3250 },
            { path: ["Mat"], value: 4000 },
        ],
    });
    // const incomes = $derived(budgetFlat.incomes);
    // const expenses = $derived(budgetFlat.expenses);
    const findIdx = (tree: Entry[], id: string): number => {
        const segments = id.split("\0").length;
        return tree.findIndex(
            (entry) =>
                entry.path.length === segments && entry.path.join("\0") === id,
        );
    };
    const getIdx = (tree: Entry[], id: string): Entry =>
        tree[findIdx(tree, id)];
    let { links, middle } = $derived(
        toSankey(toNull(budgetFlat.incomes), toNull(budgetFlat.expenses)),
    );
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="width: min(90vw, 90ch);">
        <Sankey
            {links}
            {middle}
            align="center"
            linkColor="source-target"
            format={(
                (f) => (d) =>
                    `${f(d)} sek`
            )(d3.format(",.1~f"))}
            italicKey="repeat"
            underlineKey="mutual"
            width={800}
            height={600}
            fontSize={20}
        />
        <h1>Expenses</h1>
        <ListEdit
            entries={toEditList(toNull(budgetFlat.expenses))}
            bools={{
                repeat: {
                    value: false,
                    displayName: "Repeat monthly",
                    onChange: (id, b) => {
                        getIdx(budgetFlat.expenses, id).repeat = b;
                    },
                },
                mutual: {
                    value: false,
                    displayName: "Mutual",
                    onChange: (id, b) => {
                        getIdx(budgetFlat.expenses, id).mutual = b;
                    },
                },
            }}
            onDelete={(id) => {
                let idx = findIdx(budgetFlat.expenses, id);
                budgetFlat.expenses.splice(idx, 1);
            }}
            onChangeValue={(id, v) => {
                getIdx(budgetFlat.expenses, id).value = v;
            }}
        />
        <h1>Incomes</h1>
        <ListEdit
            entries={toEditList(toNull(budgetFlat.incomes))}
            bools={{
                repeat: {
                    value: false,
                    displayName: "Repeat monthly",
                    onChange: (id, b) => {
                        getIdx(budgetFlat.incomes, id).repeat = b;
                    },
                },
            }}
            onDelete={(id) => {
                let idx = findIdx(budgetFlat.incomes, id);
                budgetFlat.incomes.splice(idx, 1);
            }}
            onChangeValue={(id, v) => {
                getIdx(budgetFlat.incomes, id).value = v;
            }}
        />
    </div>
</div>
