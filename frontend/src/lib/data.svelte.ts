import type { Data } from "./convert"
import { toNull } from "./convert"
import { backendFetch } from "./fetch"

type BackendPeriod = {
    incomes: Data
    expenses: Data
}

export const data: {
    promise: Promise<BackendPeriod>
    data: null | BackendPeriod
} = $state({
    promise: new Promise(() => {}),
    data: null,
})

function setPromise(p: Promise<Response>) {
    data.data = null
    data.promise = (async () => {
        let response = await p
        let text = await response.text()
        let lines = text.split("\n")
        let incomes: Data = [],
            expenses: Data = []

        let result = { incomes, expenses }
        data.data = result
        return result
    })()
}
export function fetchDate(year: number, month: number) {
    setPromise(backendFetch(`/items?date=${year}-${month}`))
}
export function setTestData() {
    data.data = {
        incomes: toNull([
            { path: ["CSN bidrag"], value: 5000 },
            { path: ["CSN lån"], value: 8000 },
            { path: ["Lön"], value: 8000 },
        ]),
        expenses: toNull([
            { path: ["Boende", "Person 1"], value: 3250 },
            { path: ["Boende", `Person 2`], value: 3250 },
            { path: ["Mat"], value: 3000 },
            { path: ["Mat"], value: 1000 },
        ]),
    }
    data.promise = Promise.resolve(data.data)
}
