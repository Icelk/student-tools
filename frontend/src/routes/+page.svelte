<script lang="ts">
    import Sankey from "$lib/Sankey.svelte";
    import CategorySearch from "$lib/CategorySearch.svelte";
    import { toSankey } from "$lib/convert";
    import { data as monthData, fetchData, importDefaultSuggestions, visibleItems } from "$lib/data.svelte";
    import { footerState } from "$lib/footer.svelte";
    import * as d3 from "d3";
    import { api, errorMessage } from "$lib/fetch";
    import type { components } from "$lib/api/schema";
    import toast from "svelte-french-toast";
    import { onMount } from "svelte";
    import qrcode from "qrcode-generator";

    // setTestData();
    const { middle, links } = $derived(
        monthData?.data?.incomes && monthData?.data?.expenses
            ? toSankey(visibleItems(monthData.data!.incomes), visibleItems(monthData.data!.expenses))
            : ({ middle: [], links: [] } as any),
    );

    let addOpen = $state(false);

    let settlement = $state<components["schemas"]["Settlement"] | null>(null);
    let pendingSettlement = $state<string | null>(null);
    let recordingSettlement = $state(false);
    let swishQrCode = $state<boolean[][] | null>(null);
    const selectedPeriod = $derived(`${footerState.year}-${footerState.month}`);
    const pendingStorageKey = "budget-pending-swish-settlement";

    onMount(() => {
        pendingSettlement = sessionStorage.getItem(pendingStorageKey);
    });

    async function loadSettlement(year: number, month: number, signal?: AbortSignal) {
        const { data, error } = await api.GET("/household/settlement/{year}/{month}", {
            params: { path: { year, month } },
            signal,
        });
        if (error) throw new Error(errorMessage(error));
        if (!signal?.aborted) settlement = data ?? null;
    }

    $effect(() => {
        const year = footerState.year;
        const month = footerState.month;
        const controller = new AbortController();
        settlement = null;
        void loadSettlement(year, month, controller.signal).catch((error) => {
            if (!controller.signal.aborted) console.error("Failed to load settlement", error);
        });
        return () => controller.abort();
    });

    function beginSwishPayment() {
        pendingSettlement = selectedPeriod;
        sessionStorage.setItem(pendingStorageKey, selectedPeriod);
    }

    function openSwish(event: MouseEvent, url: string) {
        beginSwishPayment();
        if (!matchMedia("(hover: hover) and (pointer: fine)").matches) return;

        event.preventDefault();
        try {
            const code = qrcode(0, "M");
            code.addData(url, "Byte");
            code.make();
            const count = code.getModuleCount();
            swishQrCode = Array.from({ length: count }, (_, row) =>
                Array.from({ length: count }, (_, column) => code.isDark(row, column)),
            );
        } catch (error) {
            toast.error(error instanceof Error ? error.message : "Could not create Swish QR code.");
        }
    }

    function clearPendingSettlement() {
        pendingSettlement = null;
        swishQrCode = null;
        sessionStorage.removeItem(pendingStorageKey);
    }

    async function confirmSwishPayment(succeeded: boolean) {
        if (!succeeded) {
            clearPendingSettlement();
            return;
        }
        recordingSettlement = true;
        const year = footerState.year;
        const month = footerState.month;
        try {
            const { data, error } = await api.POST("/household/settlement/{year}/{month}", {
                params: { path: { year, month } },
            });
            if (error) throw new Error(errorMessage(error));
            clearPendingSettlement();
            toast.success(data.message);
            await Promise.all([fetchData(year, month), loadSettlement(year, month)]);
        } catch (error) {
            toast.error(error instanceof Error ? error.message : "Could not record the payment.");
        } finally {
            recordingSettlement = false;
        }
    }
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div style="height: 3em"></div>
    <div style="width: min(90vw, 90ch);">
        {#await monthData.promise}
            Loading...
        {:then _}
            {#if monthData.data && !monthData.data.persisted}
                <div class="notice">
                    Showing suggestions copied from the immediately previous month.
                    <button onclick={() => importDefaultSuggestions().catch((error) => toast.error(error.message))}>Add default suggestions</button>
                </div>
            {/if}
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
            {#if settlement}
                {#if settlement.amount > 0}
                    <p class="settlement">You owe {settlement.recipient_name} {settlement.amount.toFixed(2)} SEK.
                        {#if settlement.swish_url}
                            {@const swishUrl = settlement.swish_url}
                            <a href={swishUrl} onclick={(event) => openSwish(event, swishUrl)}>Pay with Swish</a>
                        {/if}
                    </p>
                    {#if pendingSettlement === selectedPeriod}
                        <div class="settlement-confirmation">
                            <span>Did the Swish payment go through?</span>
                            <button disabled={recordingSettlement} onclick={() => confirmSwishPayment(true)}>
                                {recordingSettlement ? "Recording…" : "Yes, record it"}
                            </button>
                            <button disabled={recordingSettlement} onclick={() => confirmSwishPayment(false)}>No</button>
                        </div>
                    {/if}
                {:else if settlement.amount < 0}
                    <p class="settlement">Your household member owes you {Math.abs(settlement.amount).toFixed(2)} SEK.</p>
                {/if}
            {/if}
            <!-- {#if monthData.data?.persisted} -->
            <!--     <button class="reset" onclick={() => confirm("Reset this month?") && resetMonth().catch((error) => toast.error(error.message))}>Reset month</button> -->
            <!-- {/if} -->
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

{#if swishQrCode}
    <div class="qr-layer">
        <button class="qr-backdrop" aria-label="Close Swish QR code" onclick={() => (swishQrCode = null)}></button>
        <dialog open class="qr-dialog" aria-labelledby="swish-qr-title">
            <button class="qr-close" aria-label="Close" onclick={() => (swishQrCode = null)}>×</button>
            <h2 id="swish-qr-title">Pay with Swish</h2>
            <p>Scan this code with the Swish app on your phone.</p>
            <div
                class="qr-code"
                role="img"
                aria-label="Swish payment QR code"
                style:grid-template-columns={`repeat(${swishQrCode.length}, 1fr)`}
            >
                {#each swishQrCode as row, rowIndex (rowIndex)}
                    {#each row as dark, columnIndex (`${rowIndex}-${columnIndex}`)}
                        <span style:background-color={dark ? "#000000" : "#ffffff"}></span>
                    {/each}
                {/each}
            </div>
        </dialog>
    </div>
{/if}

<svelte:window onkeydown={(event) => event.key === "Escape" && (swishQrCode = null)} />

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
    .notice, .settlement { padding: 0.8rem; border-radius: 0.6rem; background: #dfdfdf; }
    .settlement-confirmation {
        display: flex;
        align-items: center;
        gap: 0.6rem;
        flex-wrap: wrap;
        padding: 0.8rem;
        border-radius: 0.6rem;
        background: #dfdfdf;
    }
    .qr-layer, .qr-backdrop {
        position: fixed;
        inset: 0;
    }
    .qr-layer {
        z-index: 20;
        display: grid;
        place-items: center;
        padding: 1rem;
    }
    .qr-backdrop {
        border: 0;
        background: #0008;
    }
    .qr-dialog {
        position: relative;
        z-index: 1;
        width: min(24rem, 90vw);
        padding: 1.25rem;
        border-radius: 0.8rem;
        background: white;
        color: #222;
        text-align: center;
        box-sizing: border-box;
        border: 0;
        margin: 0;
    }
    .qr-code {
        display: grid;
        width: min(320px, 100%);
        aspect-ratio: 1;
        margin: 1rem auto 0;
        overflow: hidden;
        box-sizing: border-box;
        border: 10px solid #ffffff;
        background-color: #ffffff;
        color-scheme: only light;
        forced-color-adjust: none;
        print-color-adjust: exact;
    }
    .qr-code * {
        color-scheme: only light;
        forced-color-adjust: none;
        print-color-adjust: exact;
    }
    .qr-close {
        position: absolute;
        top: 0.4rem;
        right: 0.6rem;
        border: 0;
        background: none;
        font-size: 1.8rem;
        cursor: pointer;
    }
</style>
