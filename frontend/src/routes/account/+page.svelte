<script lang="ts">
    import type { components } from "$lib/api/schema";
    import { goto } from "$app/navigation";
    import { page } from "$app/stores";
    import { api, appPath, errorMessage } from "$lib/fetch";
    import toast from "svelte-french-toast";

    type User = components["schemas"]["User"];
    type Household = components["schemas"]["Household"];
    let user = $state<User | null>(null);
    let household = $state<Household | null>(null);
    let displayName = $state("");
    let swishPhone = $state("");
    let inviteEmail = $state("");
    let ownShare = $state(50);
    const deleteToken = $derived($page.url.searchParams.get("delete-token"));

    async function load() {
        const accountResponse = await api.GET("/account");
        if (accountResponse.error) { goto(appPath("login/")); return; }
        user = accountResponse.data;
        displayName = user.display_name ?? "";
        swishPhone = user.swish_phone ?? "";
        const householdResponse = await api.GET("/household");
        if (!householdResponse.error) {
            household = householdResponse.data ?? null;
            ownShare = (household?.members.find((member) => member.user_id === user?.id)?.share_basis_points ?? 5000) / 100;
        }
    }

    async function save() {
        const { data, error } = await api.PATCH("/account", { body: { display_name: displayName || undefined, swish_phone: swishPhone || undefined } });
        if (error) toast.error(errorMessage(error)); else { user = data; toast.success("Account saved"); }
    }
    async function invite() {
        const { error } = await api.POST("/household/invite", { body: { email: inviteEmail } });
        if (error) toast.error(errorMessage(error)); else toast.success("Invitation sent");
    }
    async function saveShare() {
        const { data, error } = await api.PATCH("/household/shares", { body: { own_share_basis_points: Math.round(ownShare * 100) } });
        if (error) toast.error(errorMessage(error)); else { household = data; toast.success("Split updated"); }
    }
    async function logout() { await api.POST("/auth/logout"); goto(appPath("login/")); }
    async function requestDelete() {
        if (!confirm("Email a link to permanently delete your account?")) return;
        const { error } = await api.POST("/account/delete");
        if (error) toast.error(errorMessage(error)); else toast.success("Confirmation email sent");
    }
    async function confirmDelete() {
        if (!deleteToken || !confirm("Permanently delete your account and all budget data?")) return;
        const { error } = await api.POST("/account/delete/confirm", { params: { query: { token: deleteToken } } });
        if (error) toast.error(errorMessage(error)); else goto(appPath("login/"));
    }

    $effect(() => { void load(); });
</script>

<main>
    <h1>Account</h1>
    {#if user}
        <section>
            <h2>Profile</h2>
            <p>{user.email}</p>
            <label>Display name <input bind:value={displayName} /></label>
            <label>Swish phone <input type="tel" placeholder="+46701234567" bind:value={swishPhone} /></label>
            <button onclick={save}>Save</button>
        </section>
        <section>
            <h2>Shared household</h2>
            {#if household}
                {#each household.members as member}<p>{member.display_name ?? member.email}: {(member.share_basis_points / 100).toFixed(0)}%</p>{/each}
                {#if household.members.length === 2}
                    <label>Your share <input type="number" min="0" max="100" bind:value={ownShare} />%</label>
                    <button onclick={saveShare}>Update split</button>
                {:else}
                    <label>Invite by email <input type="email" bind:value={inviteEmail} /></label><button onclick={invite}>Send invitation</button>
                {/if}
            {:else}
                <label>Invite by email <input type="email" bind:value={inviteEmail} /></label><button onclick={invite}>Create household and invite</button>
            {/if}
            <p>Prefix a new item’s comment with <code>m </code> to mark it mutual. The prefix is removed when saved.</p>
        </section>
        <section><button onclick={logout}>Log out</button><button class="danger" onclick={requestDelete}>Delete account</button></section>
        {#if deleteToken}<section class="danger-zone"><h2>Confirm deletion</h2><button class="danger" onclick={confirmDelete}>Permanently delete my account</button></section>{/if}
    {/if}
</main>

<style>
    main { width: min(42rem, 90vw); margin: 2rem auto; }
    section { display: flex; flex-direction: column; gap: 0.7rem; margin: 1rem 0; padding: 1rem; border-radius: 0.8rem; background: #6f6f6f1f; }
    label { display: flex; justify-content: space-between; gap: 1rem; }
    input, button { font: inherit; padding: 0.4rem; }
    .danger { color: #8b0000; }
    .danger-zone { border: 2px solid #8b0000; }
</style>
