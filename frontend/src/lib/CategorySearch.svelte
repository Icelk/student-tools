<script lang="ts">
    import { data, postEntry } from "./data.svelte";
    import type { Data } from "./convert";
    import Fuse from "fuse.js";
    import { footerState } from "./footer.svelte";
    import toast from "svelte-french-toast";

    type Item = { name: string; category: string[]; id: string };
    type ItemExt = Item & { onlySubcategory?: boolean };

    const { close }: { close: () => void } = $props();

    function toItems(list: Data, prefix: string): Item[] {
        return list.map(({ id, category }) => ({
            name: [prefix, ...category].join(" > "),
            category: [prefix, ...category],
            id,
        }));
    }

    const items: ItemExt[] = $derived([
        ...toItems(data.data?.expenses || [], "Expenses"),
        ...toItems(data.data?.incomes || [], "Incomes"),
    ]);
    const suggestedItems: ItemExt[] = $derived(
        (data.data?.suggestions ?? []).map((suggestion, index) => {
            const prefix = suggestion.kind === "income" ? "Incomes" : "Expenses";
            const category = [prefix, ...suggestion.category];
            return { name: category.join(" > "), category, id: `suggestion-${index}` };
        }),
    );
    const categorySearchItems = $derived([
        ...items,
        ...suggestedItems,
        {
            name: "Expenses",
            id: "Expenses",
            category: ["Expenses"],
            onlySubcategory: true,
        },
        {
            name: "Incomes",
            id: "Incomes",
            category: ["Incomes"],
            onlySubcategory: true,
        },
    ]);
    const categorySearchItemsDeduped = $derived(
        Object.entries(
            Object.fromEntries(
                categorySearchItems.map((item) => [
                    item.category.join("\0"),
                    item,
                ]),
            ),
        ).map(([_k, v]) => v),
    );

    const fuse = $derived(
        new Fuse(categorySearchItemsDeduped, { keys: ["name"] }),
    );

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
                : stage === 3
                  ? "Comment"
                  : undefined,
    );

    let search = $state("");
    let results = $derived(
        search.trim() === "" || stage !== 0
            ? Object.entries(
                  Object.fromEntries(
                      categorySearchItems.map((item, i) => [
                          item.name,
                          [item, i],
                      ]),
                  ),
              ).map(([_, [item, i]]) => ({
                  refIndex: i as number,
                  item: item as ItemExt,
              }))
            : fuse.search(search),
    );
    const overflowLimit = 6;
    let overflow = $derived(results.length > overflowLimit);
    let trimmedResults = $derived(results.slice(0, overflowLimit));
    let expandedResults = $derived.by(() => {
        if (trimmedResults.length === 0) {
            return [
                {
                    refIndex: 0,
                    item: {
                        name: ["Expenses", search].join(" > "),
                        id: "Expenses" + search,
                        category: ["Expenses", search],
                        // hack
                        onlySubcategory: true,
                    },
                },
                {
                    refIndex: 0,
                    item: {
                        name: ["Incomes", search].join(" > "),
                        id: "Incomes" + search,
                        category: ["Incomes", search],
                        // hack
                        onlySubcategory: true,
                    },
                },
            ];
        } else {
            return trimmedResults;
        }
    });

    let amount = null;
    let category: string[] = $state([]);
    function handleClick(
        index: number,
        addCategory: boolean,
        requiredStage?: number,
    ) {
        if (!input.checkValidity()) return;
        if (expandedResults[index].item.category.length < 2) addCategory = true;
        if (requiredStage !== undefined && requiredStage !== stage) return;
        if (stage === 0 && expandedResults.length === 0) return;
        if (stage === 0) {
            category = expandedResults[index].item.category;
            if (addCategory) {
                stage = 1;
            } else {
                stage = 2;
            }
        } else if (stage === 1) {
            stage = 2;
            category.push(input.value);
        } else if (stage === 2) {
            stage = 3;
            amount = Number(input.value.replace(",", "."));
        } else if (stage === 3) {
            void postEntry(
                { category: category, amount: amount!, comment: input.value },
                `${footerState.year}-${footerState.month}`,
            ).then(() => toast.success("Added budget entry!")).catch((error) => toast.error(error.message));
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

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="backdrop" role="button" tabindex="0" aria-label="Close" onclick={close}></div>
<div id="container">
    <!-- pattern: not contain space or newline -->
    <input
        class="checkedInput"
        type="text"
        inputmode={stage === 2 ? "decimal" : undefined}
        name={inputMessage}
        placeholder={inputMessage}
        pattern={stage === 2
            ? "[0-9]+([.,][0-9]{1,2})?"
            : stage !== 3 && stage !== 1
              ? "([^\\x20])+"
              : undefined}
        minlength={stage === 2 ? 1 : undefined}
        required={stage > 0 && stage !== 3}
        bind:this={input}
        bind:value={search}
        onkeydown={(e) =>
            e.key === "Enter"
                ? onInputSubmit(e)
                : e.key === "Escape"
                  ? close()
                  : undefined}
    />
    <hr />
    <div>
        {#if stage === 0}
            {#each expandedResults as { refIndex, item: { name, id, onlySubcategory } }, idx}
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
                <div class="item">...</div>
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
    .backdrop {
        position: fixed;
        inset: 0;
        background: #0004;
    }
    input {
        font-size: 1.5em;
        border: none;
        background-color: white;
        padding: 0.2em;
        border-radius: 0.2em;
        font-family: inherit;
    }
    .checkedInput:invalid {
        border: 3px solid red;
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
    /* #rest { */
    /*     cursor: default; */
    /* } */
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
