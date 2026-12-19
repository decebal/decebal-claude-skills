#!/usr/bin/env bash
# The cloudflare-deploy template must survive `wrangler deploy --dry-run` for the
# top level and the staging env, or the skill hands out a config that fails on
# first use. Skips when wrangler is not installed.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
tpl="$here/../skills/cloudflare-deploy/templates/wrangler.jsonc"

if ! command -v wrangler >/dev/null; then
  echo "SKIP: wrangler not installed"
  exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/dist" "$work/src"
printf '<!doctype html><title>ok</title>\n' > "$work/dist/index.html"
printf '<!doctype html><title>404</title>\n' > "$work/dist/404.html"
cat > "$work/src/worker.ts" <<'TS'
export default {
  async fetch(): Promise<Response> {
    return Response.json({ ok: true }, { headers: { "cache-control": "private, no-store" } });
  },
};
TS

sed -e 's/<worker-name>/cf-template-test/' \
    -e 's/<www.example.com>/www.example.com/' \
    -e 's/<staging.example.com>/staging.example.com/' \
    "$tpl" > "$work/wrangler.jsonc"

if grep -v '^[[:space:]]*//' "$work/wrangler.jsonc" | grep -q '"<'; then
  echo "FAIL: unfilled placeholder left after substitution"
  exit 1
fi

cd "$work"
for env in "" staging; do
  args=(deploy --dry-run --outdir "$work/out")
  [ -n "$env" ] && args+=(--env "$env")
  if ! wrangler "${args[@]}" >"$work/log" 2>"$work/err"; then
    echo "FAIL: wrangler ${args[*]}"
    cat "$work/err"
    exit 1
  fi
  echo "  dry-run ok: ${env:-top level}"
done

# SPA variant: the asset-404 Worker must bundle against the SPA settings.
cp "$here/../skills/cloudflare-deploy/templates/spa-worker.ts" "$work/src/worker.ts"
sed -i.bak -e 's/"404-page"/"single-page-application"/' \
    -e 's#"run_worker_first": \["/api/\*"\]#"run_worker_first": ["/api/*", "/assets/*"]#' \
    "$work/wrangler.jsonc"
if ! grep -q '"/assets/\*"' "$work/wrangler.jsonc" || ! grep -q '"single-page-application",' "$work/wrangler.jsonc"; then
  echo "FAIL: SPA substitution did not apply"
  exit 1
fi
if ! wrangler deploy --dry-run --outdir "$work/out-spa" >"$work/log" 2>"$work/err"; then
  echo "FAIL: wrangler deploy --dry-run (SPA variant)"
  cat "$work/err"
  exit 1
fi
echo "  dry-run ok: SPA variant"
echo "PASS: cloudflare-deploy template"
