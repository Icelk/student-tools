import type { Link } from "./sankey.ts"

export type Data = {
    path: string
    value: number
    repeat?: boolean
}[]

type Tree = {
    value: number
    path: string[]
    children: Map<string, Tree>
}

export function toSankey(
    incomes: Data,
    expenses: Data,
): { links: Link[]; middle: number } {
    incomes = incomes.filter((v) => v.value > 0)
    expenses = expenses.filter((v) => v.value > 0)
    const it = toTree(incomes)
    const et = toTree(expenses)
    console.log(et)

    const list: Link[] = []

    const recurseIt = (tree: Tree) => {
        if (tree.path.length > 0) {
            list.push({
                ...tree,
                source: tree.path.at(-1)!,
                target: tree.path.at(-2) ?? "",
                value: tree.value,
            })
        }

        tree.children.forEach((tree) => recurseIt(tree))
    }

    const recurseEt = (tree: Tree) => {
        if (tree.path.length > 0) {
            list.push({
                ...tree,
                source: tree.path.at(-2) ?? "",
                target: tree.path.at(-1)!,
                value: tree.value,
            })
        }

        tree.children.forEach((tree) => recurseEt(tree))
    }
    recurseIt(it)
    const middle = list.length
    recurseEt(et)
    return { links: list, middle }
}

function toTree(data: Data): Tree {
    // `TODO`: support multiple occurrences of same ID
    console.log(data)
    const tree: Tree = {
        value: 0,
        path: [],
        children: new Map(),
    }
    const nextLevel = (tree: Tree, path: string[], depth: number): Tree => {
        const next = path[depth]
        const child: Tree =
            tree.children.get(next) ||
            tree.children
                .set(next, {
                    value: 0,
                    path: path.slice(0, depth + 1),
                    children: new Map(),
                })
                .get(next)!
        return path.length <= depth + 1
            ? child
            : nextLevel(child, path, depth + 1)
    }
    const getTree = (path: string[]) => nextLevel(tree, path, 0)
    data.forEach((d) => {
        const child = getTree(d.path.split("\0"))
        for (const prop in d) {
            if (prop === "path" || prop === "children") continue
            console.log("set prop", prop, d[prop])
            // @ts-ignore: just set them all
            child[prop] = d[prop]
        }
        console.log(d.path, child)
        console.log(getTree(d.path.split("\0")))
    })
    const depthFirstSearch = (tree: Tree) => {
        tree.children.forEach((t) => depthFirstSearch(t))
        tree.value += tree.children
            .values()
            .toArray()
            .reduce((acc, v) => acc + v.value, 0)
    }
    depthFirstSearch(tree)
    console.log(tree)
    // console.log(getTree(["Boende", "Person 2"]))
    return tree
}

export function toNull(data: { path: string[]; value: number }[]): Data {
    return data.map((d) => ({ ...d, path: d.path.join("\0") }))
}
export function toEditList(
    data: Data,
): { name: string; id: string; value: number; repeat: boolean }[] {
    return data.map((d) => ({
        id: d.path,
        name: d.path.replaceAll("\0", " > "),
        repeat: d.repeat ?? false,
        value: d.value,
    }))
}
