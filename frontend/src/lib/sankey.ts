export type Options = {
    links: Link[];
    format?: string | ((value: number) => string);
    align: "left" | "right" | "center";
    fontSize?: number;
    nodeLabel?: null | ((node: InternalNode) => string);
    nodeTitle?: (node: InternalNode) => string;
    nodeSort?: (node1: InternalNode, node2: InternalNode) => number;
    nodeWidth?: number;
    nodePadding?: number;
    nodeLabelPadding?: number;
    nodeStroke?: "currentColor" | string;
    nodeStrokeWidth?: number;
    nodeStrokeOpacity?: number;
    nodeStrokeLinejoin?: string;
    middleNodeName?: string;

    linkSource?: (link: Link) => string;
    linkTarget?: (link: Link) => string;
    linkValue?: (link: Link) => number;
    linkTitle?: (link: InternalLink) => string;
    linkColor: "source-target" | "source" | "target" | "currentColor" | string;
    linkStrokeOpacity?: number;
    colors?: string[];
    width: number;
    height: number;
    italicKey?: string;
    underlineKey?: string;
    marginTop?: number;
    marginRight?: number;
    marginBottom?: number;
    marginLeft?: number;
    middle: number;
};
export type Link = {
    source: string;
    target: string;
    value: number;
    mutual?: number;
};

type InternalCommon = {
    id: string;
    value: number;
    width: number;
    y0: number;
    y1: number;
    index: number;
};
export type InternalLink = InternalCommon & {
    source: InternalNode;
    target: InternalNode;
};
export type InternalNode = InternalCommon & {
    x0: number;
    x1: number;
    layer: number;
    depth: number;
    sourceLinks: InternalLink[];
    targetLinks: InternalLink[];
};
