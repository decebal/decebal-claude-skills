// SPA Worker. Pair with, in wrangler.jsonc:
//   "not_found_handling": "single-page-application",
//   "run_worker_first": ["/api/*", "/assets/*"]
// SPA mode alone answers a missing /assets/*.js with 200 index.html, so a stale
// chunk boots as HTML. Bundle files are never HTML: a miss or any HTML under
// /assets/ becomes an uncached 404. Change the prefix to the bundler's output dir.
interface Env {
  ASSETS: Fetcher;
}

const notFound = () =>
  new Response("Not found\n", {
    status: 404,
    headers: {
      "content-type": "text/plain; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    },
  });

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname.startsWith("/assets/")) {
      const response = await env.ASSETS.fetch(request);
      const type = response.headers.get("content-type") ?? "";
      if (response.status === 404 || type.startsWith("text/html")) return notFound();
      return response;
    }
    // /api/*: the app's handlers go here.
    return Response.json({ ok: true }, { headers: { "cache-control": "private, no-store" } });
  },
} satisfies ExportedHandler<Env>;
