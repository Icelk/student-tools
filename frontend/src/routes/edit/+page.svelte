<script lang="ts">
    import ListEdit from "$lib/ListEdit.svelte";
    import Sankey from "$lib/Sankey.svelte";
    import {
        toSankey,
        toEditList,
        type Data,
        type DataEntry,
    } from "$lib/convert";
    import {
        data as monthData,
        setTestData,
        deleteId,
        updateId,
    } from "$lib/data.svelte";
    import * as d3 from "d3";

    // setTestData();
    const findIdx = (tree: Data, id: string): number => {
        return tree.findIndex((entry) => entry.id === id);
    };
    const getIdx = (tree: Data, id: string): DataEntry =>
        tree[findIdx(tree, id)];

    const { data, middle, links } = $derived({
        data: monthData.data!,
        ...toSankey(
            monthData.data?.incomes || [],
            monthData.data?.expenses || [],
        ),
    });
    const expenses = $derived(toEditList(data.expenses).sort((a, b) => +b.editables.get("value")! - +a.editables.get("value")!));
    const incomes = $derived(toEditList(data.incomes).sort((a, b) => +b.editables.get("value")! - +a.editables.get("value")!));
    $effect(() => {
        console.log(monthData?.data?.incomes, data?.incomes);
    });
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="width: min(90vw, 90ch);">
        {#if !monthData.data}
            Loading...
        {:else}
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
                entries={expenses}
                editables={{
                    value: {
                        value: 0,
                        kind: "number",
                        displayName: "Value (editable)",
                        currency: "SEK",
                        onChange: (id, v) => {
                            getIdx(data.expenses, id).amount = v;
                            updateId(id);
                        }
                    },
                    repeat: {
                        value: false,
                        kind: "bool",
                        displayName: "Repeat monthly",
                        onChange: (id, b) => {
                            const v = getIdx(data.expenses, id);
                            const flags = v.flags;
                            if (b) {
                                flags.add("repeat");
                            } else {
                                flags.delete("repeat");
                            }
                            v.flags = new Set(flags);
                            updateId(id);
                        },
                    },
                    mutual: {
                        value: false,
                        kind: "bool",
                        displayName: "Mutual",
                        onChange: (id, b) => {
                            const v = getIdx(data.expenses, id);
                            const flags = v.flags;
                            if (b) {
                                flags.add("mutual");
                            } else {
                                flags.delete("mutual");
                            }
                            v.flags = new Set(flags);
                            updateId(id);
                        },
                    },
                    comment: {
                        value: "",
                        kind: "string",
                        displayName: "Comment",
                        onChange: (id, v) => {
                            getIdx(data.expenses, id).comment = v;
                            updateId(id);
                        }
                    }
                }}
                onDelete={(id) => {
                    let idx = findIdx(data.expenses, id);
                    data.expenses.splice(idx, 1);
                    deleteId(id);
                }}
            />
            <h1>Incomes</h1>
            <ListEdit
                entries={incomes}
                editables={{
                    value: {
                        value: 0,
                        kind: "number",
                        displayName: "Value (editable)",
                        onChange: (id, v) => {
                            getIdx(data.incomes, id).amount = v;
                            updateId(id);
                        }
                    },
                    repeat: {
                        value: false,
                        kind: "bool",
                        displayName: "Repeat monthly",
                        onChange: (id, b) => {
                            const v = getIdx(data.incomes, id);
                            const flags = v.flags;
                            if (b) {
                                flags.add("repeat");
                            } else {
                                flags.delete("repeat");
                            }
                            v.flags = new Set(flags);
                            updateId(id);
                        },
                    },
                    comment: {
                        value: "",
                        kind: "string",
                        displayName: "Comment",
                        onChange: (id, v) => {
                            getIdx(data.incomes, id).comment = v;
                            updateId(id);
                        }
                    }
                }}
                onDelete={(id) => {
                    let idx = findIdx(data.incomes, id);
                    data.incomes.splice(idx, 1);
                    deleteId(id);
                }}
            />
        {/if}
    </div>
</div>
