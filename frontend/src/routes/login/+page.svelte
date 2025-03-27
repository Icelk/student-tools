<script lang="ts">
    import { goto } from "$app/navigation";
    import { login } from "$lib/auth.mjs";
    import { fetchData } from "$lib/data.svelte";
    import { backendFetch } from "$lib/fetch";
    import toast from "svelte-french-toast";

    let username = $state("");
    let password = $state("");

    let registering = $state(false);
    let register = $state(false);

    async function submit() {
        if (register) {
            let future = backendFetch("account", {
                method: "POST",
                body: `${username}\n${password}`,
            });
            toast("Check your email for a verification link");
            registering = true;
            let response = await future;
            registering = false;
            if (response.ok) {
                toast.success("Registration successful");
                response = await login(username, password);
                if (!response.ok) {
                    toast.error(
                        `Failed to login after registration (internal error)!!!: ${response.headers.get("reason")}`,
                    );
                }
                toast("Redirecting you back...");
                fetchData();
                goto("../");
            } else {
                toast.error(
                    `Failed to register account: ${response.headers.get("reason")}`,
                );
            }
        } else {
            let response = await login(username, password);
            if (!response.ok) {
                console.log(response.headers);
                toast.error(
                    `Failed to login: ${response.headers.get("reason")}`,
                );
                return;
            }
            toast("Redirecting you back...");
            fetchData();
            goto("../");
        }
    }
</script>

<div style="display: flex; align-items: center; flex-direction: column;">
    <div
        style="width: min(30rem, 100%); display: flex; flex-direction: column;"
    >
        <div style="height: 20vh;"></div>
        <input
            type="text"
            name="email"
            id="email"
            placeholder="Email"
            bind:value={username}
            disabled={registering}
        />
        <input
            type="password"
            name="password"
            id="password"
            placeholder="Password"
            bind:value={password}
            disabled={registering}
            onkeydown={(e) => {
                if (e.key === "Enter") {
                    submit();
                }
            }}
        />
        <button disabled={registering} onclick={submit}
            >{register ? "Register" : "Login"}</button
        >
        <button disabled={registering} onclick={() => (register = !register)}
            >{register ? "Login instead" : "Register instead"}</button
        >
    </div>
</div>

<style>
    input,
    button {
        appearance: none;
        font-family: inherit;
        font-size: 1rem;

        border: 2px solid #4f4f4f3f;
        border-radius: 10px;
        padding: 6px;
        margin: 8px;
        background-color: #6f6f6f1f;
    }
    input:disabled,
    button:disabled {
        cursor: not-allowed;
    }
    button {
        cursor: pointer;
    }
</style>
