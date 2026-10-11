<script>
    import "./style.css";

    import { Toaster } from "svelte-french-toast";

    import { footerState } from "$lib/footer.svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/stores";
    import { fetchData } from "$lib/data.svelte";
    import { api, appPath, BASE_URL, errorMessage } from "$lib/fetch";
    import toast from "svelte-french-toast";
    import { untrack } from "svelte";

    const { children } = $props();

    const startYear = 2024;
    const date = new Date();
    const currentYear = date.getFullYear();
    const nPreviousYears = currentYear - startYear;
    const years = [
        ...Array.from(Array(nPreviousYears), (_, i) => startYear + i),
        currentYear + 1,
        currentYear,
    ];
    const months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const currentMonth = date.getMonth();
    const goToEdit = $derived($page.route.id === "/");

    /** @type {string | undefined} */
    let loadedPeriod;

    $effect(() => {
        const year = footerState.year;
        const month = footerState.month;
        const period = `${year}-${month}`;
        if (
            $page.url.pathname !== appPath("login/") &&
            loadedPeriod !== period
        ) {
            loadedPeriod = period;
            untrack(() => fetchData(year, month));
        }
    });

    $effect(() => {
        const queryToken = $page.url.searchParams.get("household-invite");
        if (queryToken) localStorage.setItem("household-invite", queryToken);
        const token = queryToken ?? localStorage.getItem("household-invite");
        if (token) {
            void api
                .POST("/household/accept", { params: { query: { token } } })
                .then(({ error, response }) => {
                    if (response.status === 401) {
                        location.href = appPath("login/");
                        return;
                    }
                    localStorage.removeItem("household-invite");
                    if (error) toast.error(errorMessage(error));
                    else toast.success("Household invitation accepted");
                    history.replaceState({}, "", BASE_URL);
                    fetchData();
                });
        }
    });
</script>

<head>
    <link
        href="https://fonts.googleapis.com/css2?family=Recursive:wght,CRSV@300..1000,1&display=swap"
        rel="stylesheet"
    />
</head>

{@render children?.()}

<div style="height: 6em;"></div>

<div bind:clientHeight={footerState.height} class="footer">
    <div
        style="width: min(70ch, 100%); display: flex; justify-content: space-between; gap: 0.75rem; flex-wrap: wrap;"
    >
        <div>
            <select name="year" id="select-year" bind:value={footerState.year}>
                {#each years as year}
                    <option value={year} selected={year === currentYear}
                        >{year}</option
                    >
                {/each}
            </select><span style="width: 1ch; display: inline-block;"
            ></span><select
                name="month"
                id="select-month"
                bind:value={footerState.month}
            >
                {#each months
                    .map((m, i) => [m, i + 1])
                    .reverse() as [month, nr]}
                    <option value={nr} selected={nr === currentMonth + 1}
                        >{month}</option
                    >
                {/each}
            </select>
        </div>
        <div>
            <label style="display: flex; align-items: center; gap: 0.2rem; margin: 0 0.4rem;">
                <input type="checkbox" bind:checked={footerState.showMutual} />
                Mutual
            </label>
            <button onclick={() => goto(goToEdit ? appPath("edit/") : BASE_URL)}
                >{goToEdit ? "Edit" : "View"}</button
            ><span style="width: 0.5em; display: inline-block;"></span><button
                class="account"
                aria-label="Account"
                onclick={() => goto(appPath("account/"))}
                ><svg
                    xmlns="http://www.w3.org/2000/svg"
                    fill="none"
                    viewBox="0 0 24 24"
                    stroke-width="1.5"
                    stroke="currentColor"
                    class="size-6"
                    height="1.5em"
                    style="vertical-align: bottom;"
                >
                    <path
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        d="M17.982 18.725A7.488 7.488 0 0 0 12 15.75a7.488 7.488 0 0 0-5.982 2.975m11.963 0a9 9 0 1 0-11.963 0m11.963 0A8.966 8.966 0 0 1 12 21a8.966 8.966 0 0 1-5.982-2.275M15 9.75a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z"
                    />
                </svg></button
            >
        </div>
    </div>
</div>

<Toaster />

<style>
    .footer {
        position: fixed;
        display: flex;
        justify-content: center;
        bottom: 0;
        background-color: #dfdfdf;
        width: 100vw;
        padding: 20px;
        box-sizing: border-box;
    }
    .footer div div {
        font-size: 1.2em;
        display: flex;
        align-items: center;
    }
    .footer select,
    .footer button {
        font-size: inherit;
        font-family: inherit;
    }
    .account {
        border: 0;
        background: none;
        padding: 0;
        border-radius: 100%;
    }
    button {
        cursor: pointer;
    }
</style>
