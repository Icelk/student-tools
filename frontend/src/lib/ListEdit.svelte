<script lang="ts">
    type Editable<T, name> = {
        displayName?: string;
        kind: name;
        value?: T;
        onChange: (id: string, newValue: T) => void;
    };
    const {
        entries,
        editables,
        onDelete,
    }: {
        entries: {
            name: string;
            readOnly?: boolean;
            ownerName?: string;
            preview?: boolean;
            id: string;
            editables: Map<string, boolean | number | string>;
        }[];
        editables: {
            [name: string]:
                | Editable<boolean, "bool">
                | (Editable<number, "number"> & { currency?: string })
                | Editable<string, "string" | "date">;
        };
        onDelete: (id: string) => void;
    } = $props();
    const nf = Intl.NumberFormat("sv-SE");
    const formatSek = (n: number) => nf.format(n).replace(",", ".");
</script>

<table>
    <thead>
        <tr>
            <th>Category</th>
            {#each Object.entries(editables) as [name, data] (name)}
                <th>{data.displayName ?? name}</th>
            {/each}
            <th></th>
        </tr>
    </thead>
    <tbody>
        {#each entries as entry (entry.id)}
            <tr>
                <td>
                    {entry.name}
                    {#if entry.readOnly}<small>{entry.preview ? "Copies when you add the first item" : entry.ownerName}</small>{/if}
                </td>
                {#each Object.entries(editables) as [id, data] (id)}
                    {#if data.kind === "number"}
                        <td>
                            <input
                                disabled={entry.readOnly}
                                type="number"
                                inputmode="decimal"
                                class="number-input"
                                value={formatSek(
                                    +(
                                        entry.editables.get(id) ??
                                        data.value ??
                                        0
                                    ),
                                )}
                                onchange={(e) => {
                                    const v = Number(
                                        e.currentTarget.value.replace(",", "."),
                                    );
                                    if (isFinite(v)) data.onChange(entry.id, v);
                                }}
                            />
                            {data.currency ?? ""}
                        </td>
                    {:else if data.kind === "string" || data.kind === "date"}
                        <td>
                            <input
                                disabled={entry.readOnly}
                                type={data.kind}
                                class={data.kind === "date"
                                    ? "text-input date-input"
                                    : "text-input"}
                                value={entry.editables.get(id)?.toString() ??
                                    data.value ??
                                    ""}
                                onchange={(e) => {
                                    data.onChange(
                                        entry.id,
                                        e.currentTarget.value,
                                    );
                                }}
                            />
                        </td>
                    {:else if data.kind === "bool"}
                        <td>
                            <div class="td-checkbox">
                                <input
                                disabled={entry.readOnly}
                                    type="checkbox"
                                    name={data.displayName ?? id}
                                    checked={!!(
                                        entry.editables.get(id) ?? data.value
                                    )}
                                    onchange={(e) => {
                                        data.onChange(
                                            entry.id,
                                            e.currentTarget.checked,
                                        );
                                    }}
                                />
                            </div>
                        </td>
                    {/if}
                {/each}
                <td>
                    <button
                        disabled={entry.readOnly}
                        class="delete"
                        aria-label="remove"
                        onclick={() => onDelete(entry.id)}
                    >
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
                                d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"
                            />
                        </svg>
                    </button>
                </td>
            </tr>
        {/each}
    </tbody>
</table>

<style>
    table {
        border: 2px solid #4f4f4f3f;
        border-radius: 20px;
        padding: 10px;
        background-color: #6f6f6f1f;
width:100%;
    }
    table tbody tr:nth-child(1) td {
        padding-top: 10px;
        /* display: flex; */
        /* flex-direction: row; */
    }
    table thead th {
        text-align: left;
        border-bottom: 2px solid #4f4f4f3f;
        padding-bottom: 2px;
        padding-left: 5px;
        padding-right: 5px;
        font-weight: 700;
    }
    .number-input,
    .text-input {
        background: none;
        border: none;
        font-size: inherit;
        font-family: inherit;
    }
    .number-input {
        width: 4em;
        text-align: right;
    }
    .text-input {
        min-width: 12em;
    }
    .date-input {
        width: 9em;
        min-width: 9em;
    }
    .td-checkbox {
        display: flex;
        justify-content: center;
    }
    .td-checkbox input {
        height: 1.8em;
        margin: 0;
        width: 2em;
        filter: saturate(0);
    }
    .delete {
        appearance: none;
        background: none;
        border: none;
        margin: 0;
        padding: 0;
        cursor: pointer;
        display: flex;
        justify-content: center;
    }
    small { display: block; opacity: 0.7; }
    .delete:disabled { visibility: hidden; }
    .delete svg {
        height: 1.8em;
        margin-top: -2px;
    }
</style>
