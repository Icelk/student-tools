<script lang="ts">
    const {
        entries,
        onChangeRepeat,
        onChangeValue,
        repeatInterval,
    }: {
        entries: { name: string; value: number; id: string; repeat: boolean }[];
        onChangeRepeat: (id: string, repeat: boolean) => void;
        onChangeValue: (id: string, value: number) => void;
        onDelete: (id: string) => void;
        repeatInterval: string;
    } = $props();

    entries.sort((a, b) => (a.id < b.id ? -1 : 1));
</script>

<table>
    <tbody>
        {#each entries as entry}
            <tr>
                <td>
                    {entry.name}
                </td>
                <td>
                    <input
                        type="number"
                        value={entry.value}
                        onchange={(e) => {
                            const v = +e.currentTarget.value;
                            if (isFinite(v)) onChangeValue(entry.id, v);
                        }}
                    />
                    SEK
                </td>
                <td>
                    Repeat {repeatInterval}
                    <input
                        type="checkbox"
                        name={`repeat ${repeatInterval}`}
                        checked={entry.repeat}
                        onchange={(e) => {
                            onChangeRepeat(entry.id, e.currentTarget.checked);
                        }}
                    />
                </td>
                <td>
                <span onclick={() => onDelete(entry.id)}>

                Delete
                </span>
                </td>
            </tr>
        {/each}
    </tbody>
</table>
