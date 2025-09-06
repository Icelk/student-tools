<script lang="ts">
    import Sankey from "$lib/Sankey.svelte";
    import CategorySearch from "$lib/CategorySearch.svelte";
    import { toSankey } from "$lib/convert";
    import { data as monthData, setTestData } from "$lib/data.svelte";
    import { footerState } from "$lib/footer.svelte";
    import * as d3 from "d3";
    import { loginStatus } from "$lib/auth.mjs";

    // setTestData();
    const { middle, links } = $derived(
        monthData?.data?.incomes && monthData?.data?.expenses
            ? toSankey(monthData.data!.incomes, monthData.data!.expenses)
            : ({ middle: [], links: [] } as any),
    );

    let addOpen = $state(false);

    const login = loginStatus("budget-jwt");
    if (login === null) {
        location.href = "login/";
    }
    console.info(`Logged in as ${login}`);
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="height: 3em"></div>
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
        {/await}
    </div>
    <div id="add-container">
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
            id="add"
            style="bottom: {footerState.height}px;"
            title="Add"
            role="button"
            tabindex="0"
            onclick={() => (addOpen = true)}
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
                    d="M12 4.5v15m7.5-7.5h-15"
                />
            </svg>
        </div>
    </div>
</div>

{#if addOpen}
    <CategorySearch close={() => (addOpen = false)} />
{/if}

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
