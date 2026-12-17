# Sharing a report in Slack

The lead-in template, the PDF and upload steps, and the run checklist for step 8 of
[report-press](../SKILL.md).

## Lead-in

At most 1,200 characters. Slack markdown: `_italic_`, `*bold*`, `<url|label>` links, `•` bullets.

```text
_<Report title>: <topic in a few words>_

<One line: the finding or recommendation, and its shape in one breath>. PDF and HTML in the thread.

What it shows
• <Proof: the strongest observed fact, with a number and a link>
• <What it caught or changed>
• <The limit or the state today, said plainly (drift, open PR, retroactive record)>

Read more
• <Where: the report in the repo, a hub page, a guide>
```

Rules:

- The title is the story's frontmatter `title`; no masthead or brand is assumed beyond what the
  story declares.
- 3 to 5 bullets under "What it shows", each a fact from the story, never a new claim.
- Every link checked before posting: Notion pages with a fetch, GitHub URLs with
  `gh api repos/<owner>/<repo>/contents/<path>` or `gh pr view`, anything else with an HTTP
  request that returns 200.
- **No signature line.** Slack appends "Sent using Claude" to each message the MCP sends; a
  hand-written one shows up twice.
- A reply into an existing thread can open with one line tying it to the thread's question.

## PDF

The page keeps each story whole across a page break, but it does not swap animated figures for
static ones before printing. Let every figure finish its beats first, then print. With
agent-browser:

```bash
agent-browser open "file://$PWD/docs/reports/<date>-<slug>.html"
agent-browser set media light
agent-browser wait 6000
agent-browser pdf "docs/reports/<date>-<slug>.pdf"
agent-browser close
```

Open the PDF and look at every page: each figure is drawn in its final state, no section is cut
mid-table. The PDF is for Slack; commit it only if the repo already keeps PDFs.
Without the binary or a browser tool there is no PDF: post the Markdown story as the file.

## Upload

One file at a time, right after asking for its URL (the URL expires). Use the exact byte size.

1. Size: `wc -c < docs/reports/<date>-<slug>.pdf`
2. `slack_get_file_upload_url` with `filename` and `content_length` = that size. Keep the
   returned `upload_url` and `file_id`.
3. POST the bytes, with the URL in a variable so it is not retyped:

   ```bash
   URL='<upload_url exactly as returned>'
   curl -sS -X POST -H "Content-Type: application/pdf" --data-binary @docs/reports/<date>-<slug>.pdf "$URL"
   ```

   Use `text/html` for the HTML and `text/markdown` for a story. A 401 means a corrupted or
   expired URL: ask for a new one.
4. `slack_complete_file_upload` with `file_id`, `channel_id` (the `C…` id, never a name),
   `thread_ts` (the lead-in's `ts`), `title`, and a one-line `initial_comment`:
   - PDF: "PDF, printed from the HTML page"
   - HTML: "HTML, one self-contained file with animated diagrams; download and open in a browser"

A file shared by `slack_complete_file_upload` cannot be re-shared or moved; confirm the
`thread_ts` before the call.

## Checklist

Before showing the user:

- [ ] Channel id and placement known: new top-level post, or reply with a parent `ts` read from
      the channel
- [ ] The story checked: `report-press check` 0 errors, or the format rules walked by hand
- [ ] HTML opened (when built): every figure drawn, no overflow, light and dark
- [ ] PDF printed after the figures finished (when built), every page looked at
- [ ] Lead-in at most 1,200 characters, no signature line, every number matches the story
- [ ] Every link in the lead-in verified this session
- [ ] Statuses the lead-in quotes re-read (PR state, checks, flow step)
- [ ] "Things to know" list written: drift, retroactive records, unverified links,
      `{{not checked}}` items the lead-in relies on

Ask for an explicit go. Offer `slack_send_message_draft` if the user wants to edit it in Slack
first.

After the go:

- [ ] Lead-in sent; its `ts` noted
- [ ] Files uploaded into that thread
- [ ] Thread read back: one lead-in, every file, one signature each
- [ ] Story committed where the repo keeps reports, indexed, on a PR
- [ ] Thread link given to the user

If something posted is wrong: tell the user which message, with its link. The MCP cannot delete
or edit it; the user removes it by hand.
