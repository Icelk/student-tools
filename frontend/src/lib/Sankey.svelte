<script lang="ts">
    import * as d3 from "d3";
    import * as d3Sankey from "d3-sankey";

    import type { Options, InternalNode, InternalLink } from "$lib/sankey";

    const p: Options & { style?: string } = $props();

    let sankeyElement = $state<SVGSVGElement | null>(null);

    function SankeyChart() {
        if (!sankeyElement) return null;

        // @ts-ignore
        let format: (value: number) => string =
            typeof p.format === "string"
                ? d3.format(p.format || ",").toString()
                : p.format;

        const getId = (id: string) => id.split("\0").at(-1) || (p.middleNodeName ?? "")
        // const getId = (id: string) => id

        const o: Options = {
            fontSize: 10,
            nodeLabel: (d) => getId(d.id),
            nodeTitle: (d) => `${getId(d.id)}\n${format(d.value)}`,
            nodeSort: undefined,
            nodeWidth: 15,
            nodePadding: 10,
            nodeLabelPadding: 6,
            nodeStroke: "currentColor",
            nodeStrokeWidth: 0,
            nodeStrokeOpacity: 1,
            nodeStrokeLinejoin: "bevel",
            linkSource: ({ source }) => source,
            linkTarget: ({ target }) => target,
            linkValue: ({ value }) => value,
            linkTitle: (d) =>
                `${getId(d.source.id)} → ${getId(d.target.id)}\n${format(d.value)}`,
            linkStrokeOpacity: 0.5,
            colors: [...d3.schemeTableau10],
            italicKey: "",
            underlineKey: "",
            marginTop: 5,
            marginRight: 1,
            marginBottom: 5,
            marginLeft: 1,
            ...p,
        };

        // Convert align from a name to a function (since d3-sankey is not part of core d3).
        let align =
            {
                left: d3Sankey.sankeyLeft,
                right: d3Sankey.sankeyRight,
                center: d3Sankey.sankeyCenter,
            }[o.align] ?? d3Sankey.sankeyJustify;

        // Compute values.
        // @ts-ignore
        const LS = d3.map(o.links, o.linkSource).map(intern);
        // @ts-ignore
        const LT = d3.map(o.links, o.linkTarget).map(intern);
        // @ts-ignore
        const LV = d3.map(o.links, o.linkValue);
        const preNodes = Array.from(d3.union(LS, LT), (id) => ({ id }));
        // @ts-ignore
        const N = d3.map(preNodes, (node: InternalNode) => node.id).map(intern);
        // @ts-ignore
        const G = d3.map(preNodes, (node: InternalNode) => node.id).map(intern);

        // Replace the input nodes and links with mutable objects for the simulation.
        const nodes: InternalNode[] = d3.map(preNodes, (_, i) => ({
            id: N[i],
        })) as any;
        const links: InternalLink[] = d3.map(o.links, (l, i) => ({
            ...l,
            source: LS[i],
            target: LT[i],
            value: LV[i],
            // mutual: LM[i],
        })) as any;

        // Ignore a group-based linkColor option if no groups are specified.
        if (!N && ["source", "target", "source-target"].includes(o.linkColor))
            o.linkColor = "currentColor";

        // Construct the scales.
        const color = d3.scaleOrdinal(N, o.colors!);

        // Compute the Sankey layout.
        d3Sankey
            .sankey()
            .nodeId(({ index: i }) => N[i!] as any)
            .nodeAlign(align)
            .nodeWidth(o.nodeWidth!)
            .nodePadding(o.nodePadding!)
            // @ts-ignore
            .nodeSort(o.nodeSort!)
            .extent([
                [o.marginLeft!, o.marginTop!],
                [o.width - o.marginRight!, o.height - o.marginBottom!],
                // @ts-ignore
            ])({ nodes, links });

        // Compute titles and labels using layout nodes, so as to access aggregate values.
        const Tl =
            o.nodeLabel === undefined
                ? N
                : o.nodeLabel == null
                  ? null
                  : // @ts-ignore
                    d3.map(nodes, o.nodeLabel);
        // @ts-ignore
        const Tt = o.nodeTitle == null ? null : d3.map(nodes, o.nodeTitle);
        // @ts-ignore
        const Lt = o.linkTitle == null ? null : d3.map(links, o.linkTitle);

        // A unique identifier for clip paths (to avoid conflicts).
        const uid = `O-${Math.random().toString(16).slice(2)}`;

        const svg = d3
            .select(sankeyElement)
            .call((selection) => selection.selectAll("*").remove())
            .attr("viewBox", [0, 0, o.width, o.height])
            .attr("style", "max-width: 100%; height: auto; height: intrinsic;");

        const node = svg
            .append("g")
            .attr("stroke", o.nodeStroke!)
            .attr("stroke-width", o.nodeStrokeWidth!)
            .attr("stroke-opacity", o.nodeStrokeOpacity!)
            .attr("stroke-linejoin", o.nodeStrokeLinejoin!)
            .selectAll("rect")
            .data(nodes)
            .join("rect")
            .attr("class", "d3-sankey-node")
            .attr("x", (d) => d.x0)
            .attr("y", (d) => d.y0)
            .attr("height", (d) => d.y1 - d.y0)
            .attr("width", (d) => d.x1 - d.x0);

        // @ts-ignore
        if (G) node.attr("fill", ({ index: i }) => color(G[i!]));
        // @ts-ignore
        if (Tt) node.append("title").text(({ index: i }) => Tt[i!]);

        const link = svg
            .append("g")
            .attr("fill", "none")
            .attr("stroke-opacity", o.linkStrokeOpacity!)
            .selectAll("g")
            .data(links)
            .join("g")
            .attr("class", "d3-sankey-link")
            .style("mix-blend-mode", "multiply");

        if (o.linkColor === "source-target")
            link.append("linearGradient")
                .attr("id", (d) => `${uid}-link-${(d as InternalLink).index}`)
                .attr("gradientUnits", "userSpaceOnUse")
                .attr("x1", (d) => (d as InternalLink).source.x1)
                .attr("x2", (d) => (d as InternalLink).target.x0)
                .call((gradient) =>
                    gradient
                        .append("stop")
                        .attr("offset", "0%")
                        .attr("stop-color", ({ source: { index: i } }) =>
                            color(G[i]),
                        ),
                )
                .call((gradient) =>
                    gradient
                        .append("stop")
                        .attr("offset", "100%")
                        .attr("stop-color", ({ target: { index: i } }) =>
                            color(G[i]),
                        ),
                );

        link.append("path")
            .attr("d", d3Sankey.sankeyLinkHorizontal())
            .attr(
                "stroke",
                o.linkColor === "source-target"
                    ? // @ts-ignore
                      ({ index: i }) => `url(#${uid}-link-${i})`
                    : o.linkColor === "source"
                      ? ({ source: { index: i } }) => color(G[i])
                      : o.linkColor === "target"
                        ? ({ target: { index: i } }) => color(G[i])
                        : o.linkColor,
            )
            // @ts-ignore
            .attr("stroke-width", ({ width }) => Math.max(1, width))
            .call(
                Lt
                    ? (path) =>
                          // @ts-ignore
                          path.append("title").text(({ index: i }) => Lt[i])
                    : () => {},
            );

        if (Tl)
            svg.append("g")
                // .attr("font-family", "sans-serif")
                .attr("font-size", p.fontSize!)
                .attr("style", "pointer-events: none;")
                .selectAll("text")
                .data(nodes)
                .join("text")
                .attr("x", (d) =>
                    d.x0 < o.width / 2
                        ? d.x1 + o.nodeLabelPadding!
                        : d.x0 - o.nodeLabelPadding!,
                )
                .attr("y", (d) => (d.y1 + d.y0) / 2)
                .attr("dy", "0.35em")
                .attr("text-anchor", (d) =>
                    d.x0 < o.width / 2 ? "start" : "end",
                )
                .attr("text-decoration", (p, i) => {
                    const links = i > o.middle ? p.targetLinks : p.sourceLinks;
                    return links.length > 0 &&
                        (links[0] as any)[o.underlineKey!]
                        ? "underline"
                        : "";
                })
                .attr("font-style", (p, i) => {
                    const links = i > o.middle ? p.targetLinks : p.sourceLinks;
                    return links.length > 0 && (links[0] as any)[o.italicKey!]
                        ? "italic"
                        : "";
                })
                // @ts-ignore
                .text(({ index: i }) => Tl[i]);

        function intern(value: Object) {
            return value !== null && typeof value === "object"
                ? value.valueOf()
                : value;
        }

        return svg.node() as SVGElement;
    }
    $effect(() => {
        if (p.links.length === 0) return;
        let sk = SankeyChart();
        return () => {
            if (sk) {
                sk.innerHTML = "";
            }
        };
    });
</script>

{#if p.links.length === 0}
    <div style="height: 648px; display: flex; align-items: end;">
        <h3 >This month seems to be empty</h3>
    </div>
{:else}
    <svg bind:this={sankeyElement} style={p.style}></svg>
{/if}

<style>
    :global(.d3-sankey-node),
    :global(.d3-sankey-link) {
        transition: filter 0.1s ease-in-out;
    }
    :global(.d3-sankey-node:hover),
    :global(.d3-sankey-link:hover) {
        filter: opacity(0.6) saturate(1.6);
    }
</style>
