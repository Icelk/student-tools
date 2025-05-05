import type { Data, DataEntry } from "./convert";
// import { toNull } from "./convert"
import { backendFetch } from "./fetch";
import { footerState } from "./footer.svelte";

type BackendPeriod = {
    incomes: Data;
    expenses: Data;
    date: string;
};

export const data: {
    promise: Promise<BackendPeriod>;
    data: null | BackendPeriod;
} = $state({
    promise: new Promise(() => {}),
    data: null,
});

export function updateId(id: string) {
    const find = <T>(d: Data, id: string, tag: T): [DataEntry, T] | void => {
        const v = d.find((entry) => entry.id === id);
        if (v) return [v, tag];
    };

    const [d, from] = (find(data.data!.incomes, id, "Incomes") ??
        find(data.data!.expenses, id, "Expenses"))!;
    console.log(d);
    backendFetch(`items?date=${data.data!.date}`, {
        method: "PATCH",
        body: `${id}\n${d.amount}\n${
            Array.from(d.flags)
                .filter((flag) => flag.trim().length > 0)
                .join(",")
        }\n${
            from + "\0" + d.category.join("\0").replace(" ", "_")
        }\n${d.comment}`,
    });
}
export function deleteId(id: string) {
    backendFetch(`items?date=${data.data!.date}`, {
        method: "DELETE",
        body: `${id}`,
    });
}
export function postEntry(
    d: { category: string[]; amount: number; comment: string },
    date: string,
) {
    backendFetch(`items?date=${date}`, {
        method: "POST",
        body: `${
            d.category.join("\0").replace(" ", "_")
        }\n${d.amount}\n${d.comment}`,
    }).then(async (response) => {
        if (!response.ok) {
            alert("couldn't add item");
            console.error(response.headers.get("reason"), response);
            return;
        }
        const id = await response.text();
        const list = d.category[0] === "Expenses"
            ? data.data!.expenses
            : data.data!.incomes;
        list.push({
            id,
            category: d.category.slice(1),
            amount: d.amount,
            comment: d.comment,
            flags: new Set(),
        });
    });
}

function setPromise(p: Promise<Response>, date: string) {
    data.data = null;
    data.promise = (async () => {
        let response = await p;
        let text = await response.text();
        let lines = text.split("\n");
        let incomes: Data = [],
            expenses: Data = [];
        let afterMail = false;
        lines.forEach((line) => {
            if (line === "") {
                afterMail = true;
                return;
            }
            if (!afterMail) return;
            let [id, amount, flags, category, ...comments] = line.split(" ");
            const comment = comments.join(" ");
            let entry: DataEntry = {
                id,
                amount: +amount,
                flags: new Set(flags.split(",")),
                category: category.replace("_", " ").split("\0").slice(1),
                comment,
            };
            if (category.startsWith("Incomes") || category.startsWith("income")) {
                incomes.push(entry);
            } else {
                expenses.push(entry);
            }
        });

        let result = { incomes, expenses, date };
        data.data = result;
        console.log(result);
        return result;
    })();
}
export function fetchData() {
    const year = footerState.year;
    const month = footerState.month;
    setPromise(backendFetch(`items?date=${year}-${month}`), `${year}-${month}`);
}
export function setTestData() {
    data.data = {
        incomes: [
            {
                id: "1",
                comment: "",
                flags: new Set(),
                category: ["CSN bidrag"],
                amount: 5000,
            },
            {
                id: "2",
                comment: "",
                flags: new Set(),
                category: ["CSN lån"],
                amount: 8000,
            },
            {
                id: "3",
                comment: "",
                flags: new Set(),
                category: ["Lön"],
                amount: 8000,
            },
        ],
        expenses: [
            {
                id: "4",
                comment: "",
                flags: new Set(),
                category: ["Boende", "Person 1"],
                amount: 3250,
            },
            {
                id: "5",
                comment: "",
                flags: new Set(),
                category: ["Boende", "Person 2"],
                amount: 3250,
            },
            {
                id: "6",
                comment: "",
                flags: new Set(),
                category: ["Mat"],
                amount: 3000,
            },
            {
                id: "7",
                comment: "",
                flags: new Set(),
                category: ["Mat"],
                amount: 1000,
            },
        ],
        date: "2025-03",
    };
    data.promise = Promise.resolve(data.data);
}
