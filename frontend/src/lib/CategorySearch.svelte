<script lang="ts">
    import { data } from "./data.svelte";
    import type { Data } from "./convert";
    import Fuse from "fuse.js";
    import { backendFetch } from "./fetch";
    import { footerState } from "./footer.svelte";

    const { close }: { close: () => void } = $props();

    function toItems(
        list: Data,
        prefix: string,
    ): { name: string; id: string }[] {
        return list.map(({ path }) => ({
            name: [prefix, ...path.split("\0")].join(" > "),
            id: prefix + "\0" + path,
        }));
    }

    const items: { name: string; id: string; onlySubcategory?: boolean }[] =
        $derived([
            ...toItems(data.data?.expenses || [], "Expenses"),
            ...toItems(data.data?.incomes || [], "Incomes"),
        ]);
    const categorySearchItems = $derived([
        ...items,
        { name: "Expenses", id: "Expenses", onlySubcategory: true },
        { name: "Incomes", id: "Incomes", onlySubcategory: true },
    ]);

    const fuse = $derived(new Fuse(categorySearchItems, { keys: ["name"] }));

    let input: HTMLInputElement;
    $effect(() => {
        input.focus();
    });

    let stage = $state(0);
    let inputMessage = $derived(
        stage === 0
            ? "Category"
            : stage === 1
              ? "Subcategory name"
              : stage === 2
                ? "SEK"
                : undefined,
    );

    let search = $state("");
    let results = $derived(
        search.trim() === "" || stage !== 0
            ? items.map((item, i) => ({ refIndex: i, item }))
            : fuse.search(search),
    );
    const overflowLimit = 6;
    let overflow = $derived(results.length > overflowLimit);
    let trimmedResults = $derived(results.slice(0, overflowLimit));
    $effect(() => {
        console.log(search, results);
    });

    let category: string[] = $state([]);
    function handleClick(
        index: number,
        addCategory: boolean,
        requiredStage?: number,
    ) {
        if (!results[index].item.id.includes("\0")) addCategory = true;
        if (requiredStage !== undefined && requiredStage !== stage) return;
        if (stage === 0 && results.length === 0) return;
        if (stage === 0) {
            category = results[index].item.id.split("\0");
            if (addCategory) {
                stage = 1;
            } else {
                stage = 2;
            }
        } else if (stage === 1) {
            stage = 2;
            // `TODO`: sanitize
            category.push(input.value);
        } else if (stage === 2) {
            // `TODO`: sanitize
            // `TODO`: set `data.data`
            // `TODO`: set flags equal to previous entry with same ID.
            backendFetch(
                `/items/value?date=${footerState.year}-${footerState.month}`,
                {
                    method: "PATCH",
                    body: `${category.join("\0")}\n${input.value}`,
                },
            );
            close();
            stage = 0;
        }
        input.value = "";
        input.focus();
    }
    function onInputSubmit(e: Event | KeyboardEvent) {
        // @ts-ignore: it's possible
        handleClick(0, e.shiftKey || e.ctrlKey);
    }
</script>

<div id="container">
    <input
        type="text"
        name={inputMessage}
        placeholder={inputMessage}
        bind:this={input}
        bind:value={search}
        onkeydown={(e) =>
            e.key === "Enter"
                ? onInputSubmit(e)
                : e.key === "Escape"
                  ? close()
                  : undefined}
        onchange={onInputSubmit}
    />
    <hr />
    <div>
        {#if stage === 0}
            {#each trimmedResults as { refIndex, item: { name, id, onlySubcategory } }, idx}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <div
                    class="item"
                    role="button"
                    tabindex="0"
                    onclick={() => handleClick(idx, false, 0)}
                >
                    {name}
                    <!-- svelte-ignore a11y_click_events_have_key_events -->
                    {#if !onlySubcategory}
                        <span
                            class="add-category"
                            role="button"
                            tabindex="0"
                            onclick={() => handleClick(idx, true, 0)}
                        >
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                fill="none"
                                viewBox="0 0 24 24"
                                stroke-width="1.5"
                                stroke="currentColor"
                                class="size-6"
                                style="height: 1.95em"
                            >
                                <path
                                    stroke-linecap="round"
                                    stroke-linejoin="round"
                                    d="M12 10.5v6m3-3H9m4.06-7.19-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z"
                                />
                            </svg>
                        </span>
                    {/if}
                </div>
            {/each}
            {#if overflow}
                <div id="item">...</div>
            {/if}
        {/if}
    </div>
</div>

<style>
    #container {
        position: fixed;
        top: 50%;
        left: 50%;
        transform: translate(-50%, -50%);
        width: min(50ch, 100vw);
        background-color: #dfdfdf;
        display: flex;
        flex-direction: column;
        padding: 2em;
        border-radius: 1em;
        box-shadow: 2em 2em 3em #0000006f;
    }
    input {
        font-size: 1.5em;
        border: none;
        background-color: white;
        padding: 0.2em;
        border-radius: 0.2em;
        font-family: inherit;
    }
    .item {
        padding: 1em;
        border-radius: 0.5em;
        font-size: 1.2em;
        position: relative;
        cursor: pointer;
        user-select: none;
        margin: 0.5em;
    }
    .item:nth-child(1) {
        background-color: #0000001f;
    }
    .item:hover {
        background-color: #0000002f;
    }
    #rest {
        cursor: default;
    }
    .add-category {
        position: absolute;
        right: 0;
        top: 0;
        padding: 0.5em;
    }
    .add-category:hover {
        background-color: #0000003f;
        border-radius: 0.5em;
    }
</style>
