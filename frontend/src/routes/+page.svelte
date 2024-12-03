<script lang="ts">
    import ListEdit from "$lib/ListEdit.svelte";
    import Sankey from "$lib/Sankey.svelte";
    import CategorySearch from "$lib/CategorySearch.svelte";
    import { toSankey, toNull, toEditList } from "$lib/convert";
    import { data as monthData, setTestData } from "$lib/data.svelte";
    import { footerState } from "$lib/footer.svelte";
    import * as d3 from "d3";

    type Entry = {
        path: string;
        value: number;
        repeat?: boolean;
        mutual?: boolean;
    };

    setTestData();
    const findIdx = (tree: Entry[], id: string): number => {
        return tree.findIndex((entry) => entry.path === id);
    };
    const getIdx = (tree: Entry[], id: string): Entry =>
        tree[findIdx(tree, id)];

    const { data, middle, links } = $derived({
        data: monthData.data!,
        ...toSankey(monthData.data.incomes, monthData.data.expenses),
    });
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="width: min(90vw, 90ch);">
        {#await monthData.promise}
            Loading...
        {:then _}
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
                entries={toEditList(data.expenses)}
                bools={{
                    repeat: {
                        value: false,
                        displayName: "Repeat monthly",
                        onChange: (id, b) => {
                            console.log(
                                id,
                                data.expenses,
                                findIdx(data.expenses, id),
                            );
                            getIdx(data.expenses, id).repeat = b;
                            console.log(data.expenses);
                        },
                    },
                    mutual: {
                        value: false,
                        displayName: "Mutual",
                        onChange: (id, b) => {
                            getIdx(data.expenses, id).mutual = b;
                        },
                    },
                }}
                onDelete={(id) => {
                    let idx = findIdx(data.expenses, id);
                    data.expenses.splice(idx, 1);
                }}
                onChangeValue={(id, v) => {
                    getIdx(data.expenses, id).value = v;
                }}
            />
            <h1>Incomes</h1>
            <ListEdit
                entries={toEditList(data.incomes)}
                bools={{
                    repeat: {
                        value: false,
                        displayName: "Repeat monthly",
                        onChange: (id, b) => {
                            getIdx(data.incomes, id).repeat = b;
                        },
                    },
                }}
                onDelete={(id) => {
                    let idx = findIdx(data.incomes, id);
                    data.incomes.splice(idx, 1);
                }}
                onChangeValue={(id, v) => {
                    getIdx(data.incomes, id).value = v;
                }}
            />
        {/await}
    </div>
    <div id="add-container">
        <div id="add" style="bottom: {footerState.height}px;" title="Add">
            <svg
                xmlns="http://www.w3.org/2000/svg"
                fill="none"
                viewBox="0 0 24 24"
                stroke-width="1.5"
                stroke="currentColor"
                class="size-6"
            >
                <path
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    d="M12 4.5v15m7.5-7.5h-15"
                />
            </svg>
        </div>
    </div>
</div>

<CategorySearch close={() => console.log("close")} />

<style>
    #add {
        position: absolute;
        right: 0;
        /* magic value : footer hight*/
        bottom: 69px;
        height: 3em;
        width: 3em;
        margin: 1em;
        padding: 0.5em;
        background-color: #dfdfdf;
        border-radius: 45%;
        cursor: pointer;
    }
    #add-container {
        position: fixed;
        display: flex;
        align-items: end;
        bottom: 0;
        width: min(90ch, 90vw);
    }
</style>
