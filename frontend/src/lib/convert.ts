import type { Link } from "./sankey.ts";

export type DataEntry = {
    id: string;
    amount: number;
    comment: string;
    category: string[];
    flags: Set<string>;
    transactionDate: string;
    preview: boolean;
    canEdit: boolean;
    ownerName: string;
};
export type Data = DataEntry[];

type Tree = {
    value: number;
    path: string[];
    children: Map<string, Tree>;
};

export function toSankey(
    incomes: Data,
    expenses: Data,
): { links: Link[]; middle: number } {
    incomes = incomes.filter((v) => v.amount > 0);
    expenses = expenses.filter((v) => v.amount > 0);
    const it = toTree(incomes);
    const et = toTree(expenses);
    const list: Link[] = [];

    const recurseIt = (tree: Tree) => {
        if (tree.path.length > 0) {
            list.push({
                ...tree,
                source: tree.path.length === 0
                    ? ""
                    : "Incomes\0" + tree.path.join("\0"),
                target: tree.path.length === 1
                    ? ""
                    : "Incomes\0" + tree.path.slice(0, -1).join("\0"),
                value: tree.value,
            });
        }

        tree.children.forEach((tree) => recurseIt(tree));
    };

    const recurseEt = (tree: Tree) => {
        if (tree.path.length > 0) {
            list.push({
                ...tree,
                target: tree.path.length === 0
                    ? ""
                    : "Expenses\0" + tree.path.join("\0"),
                source: tree.path.length === 1
                    ? ""
                    : "Expenses\0" + tree.path.slice(0, -1).join("\0"),
                value: tree.value,
            });
        }

        tree.children.forEach((tree) => recurseEt(tree));
    };
    recurseIt(it);
    const middle = list.length;
    recurseEt(et);
    return { links: list, middle };
}

function toTree(data: Data): Tree {
    const tree: Tree = {
        value: 0,
        path: [],
        children: new Map(),
    };
    const nextLevel = (tree: Tree, path: string[], depth: number): Tree => {
        const next = path[depth];
        const child: Tree = tree.children.get(next) ||
            tree.children
                .set(next, {
                    value: 0,
                    path: path.slice(0, depth + 1),
                    children: new Map(),
                })
                .get(next)!;
        return path.length <= depth + 1
            ? child
            : nextLevel(child, path, depth + 1);
    };
    const getTree = (path: string[]) => nextLevel(tree, path, 0);
    data.forEach((d) => {
        const child = getTree(d.category);
        for (const prop in d) {
            if (prop === "path" || prop === "children") continue;
            //@ts-ignore
            if (prop === "amount" && isFinite(child[prop])) {
                // @ts-ignore: just set them all
                child[prop] = +child[prop] + +d[prop];
            } else {
                // @ts-ignore: just set them all
                child[prop] = d[prop];
            }
        }
        //@ts-ignore
        child.value = child.amount;
        //@ts-ignore
        if (child?.flags.has("repeat")) child.repeat = true;
        //@ts-ignore
        if (child?.flags.has("mutual")) child.mutual = true;
    });
    const depthFirstSearch = (tree: Tree) => {
        tree.children.forEach((t) => depthFirstSearch(t));
        tree.value += tree.children
            .values()
            .toArray()
            .reduce((acc, v) => acc + v.value, 0);
    };
    depthFirstSearch(tree);
    return tree;
}

export function toEditList(data: Data): {
    name: string;
    id: string;
    editables: Map<string, string | boolean | number>;
    readOnly: boolean;
    ownerName: string;
    preview: boolean;
}[] {
    return (data ?? []).map((d) => {
        const editables: [string, string | boolean | number][] = [
            ...d.flags,
        ].map((flag) => [flag, true]);
        editables.push(["value", d.amount]);
        editables.push(["comment", d.comment]);
        editables.push(["date", d.transactionDate]);
        return {
            id: d.id,
            readOnly: !d.canEdit || d.preview,
            ownerName: d.ownerName,
            preview: d.preview,
            name: d.category.join(" > "),
            editables: new Map(editables),
        };
    });
}
