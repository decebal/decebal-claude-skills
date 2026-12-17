# Markdy scenes for C4

Verified with `@markdy/cli` 1.5.8: each scene below passes `markdy check`, exports
with `markdy render`, and was looked at as an SVG. The grammar moves between
releases; pin the version and re-run this page's scenes after an upgrade.

## The CLI

Install once into a plain directory, then run the entry file itself:

```bash
bun add --cwd ~/.local/share/markdy @markdy/cli@1.5.8
bun ~/.local/share/markdy/node_modules/@markdy/cli/dist/index.js check docs/
```

The CLI only runs when the path it is started from is its real path
(`dist/index.js` compares `import.meta.url` with `process.argv[1]`). Through
`bunx`, `node_modules/.bin/markdy`, a global install, or any path with a symlink
in it (on macOS `/tmp` is one; use `/private/tmp`), it exits 0 and does nothing:
no output, no file. If a command prints nothing, check the path before anything
else.

| Step | Command (`MARKDY` = the `bun …/dist/index.js` line above) |
|---|---|
| Check | `MARKDY check <file-or-dir>` (exit 1 names the line and the fix) |
| Export | `MARKDY render <name>.markdy --out <name>.svg --offline --no-open` |
| Strip the watermark | `sed -i '' '/<!-- Watermark -->/,/<\/g>/d' <name>.svg` (GNU sed: `sed -i`) |

The export always ends with a `Powered by Markdy` group; the `sed` line removes
exactly that group and leaves a valid SVG.

## System Context (L1)

```markdy
scene type=architecture
layout LR
user Customer "Customer"
user Support "Support agent"
user Admin "Admin"
service Shop "Online shop"
service Payments "Payment provider"
service Email "Email service"
service Identity "Identity provider"
database Warehouse "Stock system"
group shop "Online shop system": Shop
beat reveal "Context":
  show $nodes stagger=50ms
beat flow "Relations":
  Customer -> Shop "HTTPS"
  Support -> Shop "HTTPS"
  Admin -> Shop "HTTPS"
  Shop -> Payments "charges"
  Shop -> Identity "sign-in, OIDC"
  Shop ~> Email "receipts"
  Shop -> Warehouse "stock levels"
```

## Container (L2)

```markdy
scene type=architecture
layout TB
user Customer "Customer"
browser Web "Web app"
service Api "API"
database Db "Postgres"
runtime Worker "Worker"
service Payments "Payment provider"
group sys "The system": Web Api Db Worker
beat reveal "Containers":
  show $nodes stagger=50ms
beat flow "Requests":
  Customer -> Web "HTTPS"
  Web -> Api "JSON/HTTPS"
  Api -> Db "SQL"
  Api ~> Worker "jobs"
  Api -> Payments "charges"
```

## Component (L3)

```markdy
scene type=architecture
layout LR
browser Web "Web app"
service Router "HTTP router"
service Orders "Orders service"
service Repo "Orders repository"
database Db "Postgres"
group api "API container": Router Orders Repo
beat reveal "Components":
  show $nodes stagger=50ms
beat flow "Place an order":
  Web -> Router "POST /orders"
  Router -> Orders "place()"
  Orders -> Repo "save()"
  Repo -> Db "INSERT"
```

## Data flow (sequence)

```markdy
scene type=sequence
participant Customer "Customer"
participant Shop "Online shop"
participant Payments "Payment provider"
beat order "1. Customer pays":
  Customer -> Shop "POST /checkout"
beat charge "2. Charge":
  Shop -> Payments "charge card"
  Shop <- Payments "approved"
beat answer "3. Receipt":
  Customer <- Shop "order confirmed"
```

## Grammar, the subset verified

- Line 1: `scene type=architecture` (L1–L3) or `scene type=sequence` (data flow).
- `layout LR` or `layout TB` (architecture only).
- Nodes, unindented: `<kind> <Id> "Label"`. Ids are single words. Kinds used
  here: `user` (a person), `browser` (a web app), `service`, `runtime`,
  `database`; `participant` in a sequence.
- Groups, unindented: `group <id> "Label": Id1 Id2 …` = a C4 system or
  container boundary.
- Beats: `beat <id> "Caption":` then two-space-indented lines. Edges live inside
  beats: `A -> B "label"` (call), `A ~> B "label"` (async, dashed),
  `A <- B "label"` (return).

## Traps already hit

- `client` draws a person icon. Use `browser` for a web app.
- A group whose members span more than one row in `layout LR` loses its label
  off the top of the export. Use `layout TB` for those, then look at the SVG.
- `markdy import --from mermaid` (and the markdy MCP `transpile_to_markdy`)
  turned a 19-element Mermaid `C4Context` into 5 garbled nodes and no edges.
  Convert by hand.
- C4 element descriptions and relation technologies have no slot of their own:
  keep labels short (about 20 characters) and put detail in the prose under the
  figure.
- The markdy MCP validator adds governance rules ("API Gateway Required") that do
  not apply to a C4 view; run it with `checkArchitecture: false`.
