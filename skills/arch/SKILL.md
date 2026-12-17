---
name: arch
description: Explain and diagram how a system or module works. Diagram mode draws C4 architecture views — System Context (L1), Container (L2), Component (L3), plus a data-flow sequence — as Markdy scenes exported to a committed SVG, with Mermaid as the fallback. Walkthrough mode reads the code first and explains one module with real file:line anchors, a data-flow and a dependency diagram. Use when the user asks for a "C4 diagram", an "architecture diagram", a "system context", "container" or "component diagram", a "data-flow diagram" of a service, to "document system structure", or explicitly for a walkthrough — "explain the Y module", "onboard me onto X", "walk me through the X module". A quick question about code gets a direct answer, not this skill.
---

# Architecture: diagrams and walkthroughs

One skill owns every architecture figure: the C4 views of a system and the diagrams inside a
module walkthrough. Pick the mode from the request.

| Mode | When | Output |
|---|---|---|
| **Diagram** | "C4 diagram", "architecture diagram", "document system structure" | C4 views as Markdy scenes + exported SVG, embedded in a `.md` |
| **Walkthrough** | "explain the X module", "onboard me onto X", "walk me through X" | an evidence-backed explanation with `file:line` anchors and two diagrams |

Both modes follow the same [diagram rules](#diagram-rules).

## Diagram mode (C4 + Markdy)

Produce C4 architecture diagrams as [Markdy](https://markdy.com) scenes: a `.markdy` source and
the SVG exported from it, both committed, with the `.md` embedding the SVG. C4 has four nested
zoom levels; pick the ONE the reader needs and draw exactly that level.

| Level | Name | Answers | Audience | Markdy scene |
|---|---|---|---|---|
| L1 | System Context | How does the system fit into the world? Who uses it, what does it talk to? | everyone | `type=architecture`, one `group` for the system |
| L2 | Container | What deployable/runnable pieces make it up (apps, services, DBs)? | developers, ops | `type=architecture`, `group` = system boundary |
| L3 | Component | What are the major parts inside ONE container? | developers of that container | `type=architecture`, `group` = the container |
| L4 | Code | Classes/functions inside one component | rarely useful — **usually skip** | none; Mermaid `classDiagram` if truly needed |
| — | Data flow | What is the ordered sequence of messages for one scenario? | developers | `type=sequence` |

L4 is almost always noise the IDE already shows — default to skipping it. Most useful
deliverables are L1 + L2, plus a data-flow diagram for the tricky path.

1. **Identify the level the reader needs.** Ask "who reads this and what decision do they make?"
   A newcomer orienting → L1. A developer wiring services → L2. A developer inside one service →
   L3. Debugging an ordered exchange → data flow. When unsure, start at L1 and only go deeper
   where a real question remains.
2. **Check the Markdy CLI runs** (install and invocation in
   [references/markdy.md](references/markdy.md)). If it cannot run here, use the
   [Mermaid fallback](#mermaid-fallback) instead of steps 3–6.
3. **Write the scene** to `<doc-dir>/diagrams/<name>.markdy` from the matching template in
   [references/markdy.md](references/markdy.md). Replace every placeholder with a real component
   name and a real relationship. Do not ship a template with `Online shop` / `Payment provider`
   still in it.
4. **Check it**: `markdy check <name>.markdy` must pass. Exit 1 names the line and the fix.
5. **Export and strip the watermark**: `markdy render <name>.markdy --out <name>.svg --offline
   --no-open`, then remove the `Powered by Markdy` group (the `sed` line in the reference). Open
   the SVG and look at it: every node and label inside the canvas, group labels visible, no edge
   label sitting on the wrong line.
6. **Embed it in the `.md`** under a heading naming the level: `![<caption>](diagrams/<name>.svg)`,
   a link to the `.markdy` source, and a one-line caption that carries the legend. Commit the
   `.markdy` and the `.svg` together; re-export whenever the source changes.

## Walkthrough mode

Turn "explain the X module" into a structured, evidence-backed explanation. The output is always
the same shape, so a reader knows where to look for each answer.

**Read the code first, efficiently.** Never explain from the name or from memory. Map the code,
then read only the load-bearing files: grep and glob to build the map, ranged reads for the
sections that matter, a full-file read as the last resort. See
[references/exploration-strategy.md](references/exploration-strategy.md) for the entry-points →
types → call-sites loop and when to stop. Anchor every claim to code you actually read.

| Depth | When | Sections |
|---|---|---|
| **Quick** | orientation, "just give me the gist" | Purpose + Key Files + the data-flow diagram |
| **Full** | onboarding, a change is coming, a design review | all 7 sections below |

Default to Quick unless the ask is clearly deep. Offer to expand.

1. **Purpose** — 1-2 sentences. The problem this module solves, not a restatement of its name.
2. **Architecture Context** — where it sits in the system and who calls it. If a C4 view exists,
   reference it; if one would help and none exists, offer to draw it in diagram mode.
3. **Key Files** — a bullet per file, each `path:line — one-line role`, with real anchors from
   your reads. 3-8 bullets; if you need more, the module is really several — say so.
4. **Data Flow** — a sequence diagram of how data moves through it for the main scenario.
5. **Dependency Graph** — a flowchart showing BOTH directions: what the module depends on
   (upstream) and what depends on it (downstream).
6. **Key Design Decisions** — why it is built this way, not just what it is. Link any ADR or
   decision record you find (`docs/adr/`, `docs/decisions/`, `DECISIONS.md`, RFCs). Note
   trade-offs and non-obvious constraints.
7. **Common Modifications** — the 2-4 changes a dev typically makes here and the exact `file:line`
   each one starts from ("add a new X → register in `foo.rs:120`").

The two diagrams: in an answer in the conversation, draw them as inline Mermaid
(`sequenceDiagram`, `flowchart`) from [references/diagram-patterns.md](references/diagram-patterns.md).
When the walkthrough is written to a committed doc, draw them as in diagram mode (a `type=sequence`
scene, an architecture scene for the dependency graph) so the doc keeps one diagram toolchain.

Steps: **locate** the module (glob for the path, grep the name for its call sites and entry
point); **map** it (data types first, then the entry point); **read** the load-bearing files,
following imports outward one hop at a time, and stop when the map explains the behaviour;
**write** the sections for the chosen depth; **verify** every `file:line` anchor and every arrow
against what you read.

- **Anchors are real or absent.** A wrong `file:line` is worse than none.
- **Explain the current code**, not its history. No "this used to…", no narration of your
  exploration.
- **Say what you did not read.** If a branch of the module went unexplored, name it as a gap
  rather than guessing what it does.

## Diagram rules

- **One level per diagram.** Never mix a context view and a component view in the same diagram.
  Draw separate diagrams and stack them, zooming in as you go down.
- **Name every box with a real component**, never an opaque id. `Payments Service`,
  `Postgres (orders)`, `Stripe API` — not `svc-1`, `node_a`, `ModuleA`. (Node ids are fine; the
  *label* the reader sees must be a name they can act on.)
- **Keep context (L1) diagrams to under ~10 boxes.** If it needs more, you are drawing a container
  diagram — drop to L2.
- **Put the legend in the caption**, not in floating boxes on the canvas. One italic line under
  the diagram: what the shapes, colours and arrows mean and the scenario.
- **Label every arrow** with the relationship or protocol (`reads from`, `HTTPS`, `publishes to`)
  — an unlabelled arrow is an unanswered question.
- **Every arrow reflects a dependency you saw**, in the code or the deployment config.
- **The SVG is generated, the `.markdy` is the source.** Never hand-edit the SVG.
- Diagrams should reflect the real layering. If the system follows the presentation →
  application → domain ← infrastructure direction, the diagram shows it and dependency arrows
  point the legal way. See [../../rules/layer-boundaries.md](../../rules/layer-boundaries.md).

## Mermaid fallback

**An existing Mermaid diagram stays Mermaid.** When editing a doc that already draws its C4 views
in Mermaid, edit them in Mermaid; convert to Markdy only when the user asks. Converting is by
hand: `markdy import --from mermaid` drops the C4 elements (see the reference).

When the Markdy CLI cannot run, draw the diagram as a ```` ```mermaid ```` block in the `.md` from
[references/c4-templates.md](references/c4-templates.md); GitHub, GitLab and most doc tools render
it inline. If the mermaid-check skill is installed, run it on the block.

Mermaid's dedicated C4 diagram types (`C4Context`, `C4Container`, `C4Component`) are
**experimental** — the syntax and especially auto-layout are unstable and can render poorly or
differ across Mermaid versions and renderers. When fidelity or portability matters, use a plain
`flowchart`/`graph` (for the structural levels) or `sequenceDiagram` (for data flow) instead.
`references/c4-templates.md` provides both a `C4*` template and a plain-diagram fallback for each
level.
