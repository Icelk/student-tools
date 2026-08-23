<script lang="ts">
    import { api, errorMessage } from "$lib/fetch";
    import toast from "svelte-french-toast";

    let email = $state("");
    let sending = $state(false);
    let sent = $state(false);

    async function submit() {
        sending = true;
        const { error } = await api.POST("/auth/login", { body: { email } });
        sending = false;
        if (error) {
            toast.error(errorMessage(error));
            return;
        }
        sent = true;
        toast.success("Login link sent");
    }
</script>

<main>
    <section>
        <h1>Sign in</h1>
        {#if sent}
            <p>Check your email and open the single-use login link within 15 minutes.</p>
            <button onclick={() => (sent = false)}>Use another email</button>
        {:else}
            <p>No password needed. We’ll email you a secure login link.</p>
            <input type="email" name="email" placeholder="Email" autocomplete="email" bind:value={email} disabled={sending} onkeydown={(event) => event.key === "Enter" && submit()} />
            <button disabled={sending || !email.includes("@")} onclick={submit}>{sending ? "Sending…" : "Email login link"}</button>
        {/if}
    </section>
</main>

<style>
    main { min-height: 80vh; display: grid; place-items: center; }
    section { width: min(28rem, 90vw); display: flex; flex-direction: column; gap: 0.8rem; }
    input, button { font: inherit; padding: 0.7rem; border: 2px solid #4f4f4f3f; border-radius: 0.6rem; }
    button { cursor: pointer; }
</style>
