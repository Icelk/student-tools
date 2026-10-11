import type { components } from "$lib/api/schema";
import type { Data, DataEntry } from "./convert";
import { api, errorMessage } from "./fetch";
import { footerState } from "./footer.svelte";

type ApiMonth = components["schemas"]["Month"];
type ApiItem = components["schemas"]["Item"];
type BackendPeriod = {
    incomes: Data;
    expenses: Data;
    date: string;
    persisted: boolean;
    suggestions: components["schemas"]["CategorySuggestion"][];
};

export const data: {
    promise: Promise<BackendPeriod>;
    data: BackendPeriod | null;
} = $state({
    promise: new Promise(() => {}),
    data: null,
});

function fromApi(item: ApiItem): DataEntry {
    return {
        id: item.id,
        amount: item.amount,
        comment: item.comment,
        category: item.category,
        flags: new Set([
            ...(item.recurring ? ["repeat"] : []),
            ...(item.mutual ? ["mutual"] : []),
        ]),
        transactionDate: item.transaction_date,
        preview: item.preview,
        canEdit: item.can_edit,
        ownerName: item.owner_name,
    };
}

function fromMonth(month: ApiMonth): BackendPeriod {
    const result: BackendPeriod = {
        incomes: month.items.filter((item) => item.kind === "income").map(
            fromApi,
        ),
        expenses: month.items.filter((item) => item.kind === "expense").map(
            fromApi,
        ),
        date: `${month.year}-${String(month.month).padStart(2, "0")}`,
        persisted: month.persisted,
        suggestions: month.suggestions,
    };
    data.data = result;
    return result;
}

export async function updateId(id: string) {
    const entry = [
        ...(data.data?.incomes ?? []),
        ...(data.data?.expenses ?? []),
    ].find((item) => item.id === id);
    if (!entry || entry.preview || !entry.canEdit) return;
    const { error } = await api.PATCH("/items/{id}", {
        params: { path: { id } },
        body: {
            amount: entry.amount,
            category: entry.category,
            comment: entry.comment,
            recurring: entry.flags.has("repeat"),
            mutual: entry.flags.has("mutual"),
            transaction_date: entry.transactionDate,
        },
    });
    if (error) throw new Error(errorMessage(error));
}

export async function deleteId(id: string) {
    const { error } = await api.DELETE("/items/{id}", {
        params: { path: { id } },
    });
    if (error) throw new Error(errorMessage(error));
}

export async function postEntry(
    entry: { category: string[]; amount: number; comment: string },
    date: string,
) {
    const [year, month] = date.split("-").map(Number);
    const now = new Date();
    const day = now.getFullYear() === year && now.getMonth() + 1 === month
        ? now.getDate()
        : 1;
    const mutual = entry.comment.startsWith("m ");
    const comment = mutual ? entry.comment.slice(2).trim() : entry.comment;
    const { error } = await api.POST("/items", {
        body: {
            kind: entry.category[0] === "Incomes" ? "income" : "expense",
            amount: entry.amount,
            category: entry.category.slice(1),
            comment,
            recurring: false,
            mutual,
            transaction_date: `${year}-${String(month).padStart(2, "0")}-${
                String(day).padStart(2, "0")
            }`,
        },
    });
    if (error) throw new Error(errorMessage(error));
    await fetchData();
}

export function fetchData(
    year = footerState.year,
    month = footerState.month,
) {
    data.data = null;
    data.promise = (async () => {
        const response = await api.GET("/months/{year}/{month}", {
            params: { path: { year, month } },
        });
        if (response.error) {
            throw new Error(errorMessage(response.error));
        }
        return fromMonth(response.data);
    })();
    return data.promise;
}

export async function importDefaultSuggestions() {
    const { data: month, error } = await api.POST(
        "/months/{year}/{month}/template",
        {
            params: {
                path: { year: footerState.year, month: footerState.month },
            },
        },
    );
    if (error) throw new Error(errorMessage(error));
    return fromMonth(month);
}

export async function resetMonth() {
    const { error } = await api.DELETE("/months/{year}/{month}", {
        params: { path: { year: footerState.year, month: footerState.month } },
    });
    if (error) throw new Error(errorMessage(error));
    return fetchData();
}

export function setTestData() {
    data.data = {
        incomes: [],
        expenses: [],
        date: "2025-03",
        persisted: true,
        suggestions: [],
    };
    data.promise = Promise.resolve(data.data);
}

export function visibleItems(items: Data = []): Data {
    return items.filter((item) => footerState.showMutual || !item.flags.has("mutual"));
}
