---
name: open-pr
description: Open a chalkbook pull request, or refresh an open one's Screenshots, following the repo's PR policy. Picks the base (main or a stack with gh stack), attaches the changed @visual baselines from `cargo xtask pr-shots`, smoke-tests the change through the Playwright MCP, fills the PR template and checks the result. Use whenever opening a PR in this repo, or after UI changes to a branch that already has one.
---

# open-pr

Opens a PR that follows the policy in `AGENTS.md` and the decisions in [PR screenshots for UI changes (#20)](https://github.com/p-jackson/chalkbook/issues/20). Agent PRs and hand-written PRs look the same: both use `.github/pull_request_template.md`.

Run every `gh stack` command in its non-interactive form (`view --json`, `submit --auto`, `rebase`, `push`, `init <branches>`); never one that opens a prompt or an editor.

If the current branch already has an open PR (`gh pr view --json number,baseRefName,body`), skip to **Update mode**.

## 1. Confirm the gate passed

1. `git status --porcelain` is empty: everything, including baselines, is committed.
2. `cargo xtask check` passes on that commit. If it fails, stop and fix the cause; never open a PR on a red gate.

Find the issue the branch implements (the branch name or the commits usually say; otherwise ask). Read it: `gh issue view <n> --json number,title,body`.

## 2. Pick the base

Check the issue's blockers: `gh issue view <n> --json blockedBy --jq '.blockedBy.nodes[] | "\(.number) \(.state)"'`.

- **Every blocker is closed:** the base is `main`.
- **A blocker is open and has an open PR:** stack on that PR's branch. Find it with `gh pr list --state open --json number,headRefName,body --jq '.[] | select(.body | test("(?i)closes #<blocker>\\b")) | .headRefName'`. If that branch is already in a stack, `gh stack checkout <branch>` and add this branch on top. Otherwise run `gh stack init --base main <blocker-branch> <this-branch>`. Then `gh stack rebase`, and run `cargo xtask check` again on the rebased branch. Use the `gh-stack` skill for the details.
- **A blocker is open with no PR:** stop and tell the user. The issue isn't startable yet.
- **The slice is too big to review as one PR:** split it into layers along crate boundaries in one stack, for example `domain`+`db`, then `ui`, then `web`+e2e, each passing `cargo xtask check` on its own. Run steps 3–7 for each layer, against that layer's base.

The **base** below means the branch this PR merges into: `main`, or the layer below it in a stack.

## 3. Changed baselines

```sh
cargo xtask pr-shots --base <base>
```

It writes before/after copies of every `@visual` baseline changed since the merge-base with `<base>` to `target/pr-shots/`, and prints the *Baselines changed* markdown and the matching `--attach` arguments. Use them exactly as printed: the selection is mechanical, never picked by hand. Run it against the layer's own base, never always `main`, so a stacked layer shows only its own changes.

## 4. 🤖 Smoke test

Use the change as a user would, through the Playwright MCP (`.mcp.json`: WebKit at iPhone 15).

1. Start the app in the background with `cargo xtask dev` and read the URL from the `listening on` line. It serves a fresh database with a frozen clock. Until fixtures land (`cargo xtask dev --fixture <name>`, #26), there's no seeded data. Name the fixture for each case once it exists; until then say "no fixture".
2. Drive the pages the change touches with the MCP's browser tools: navigate, snapshot, click and type, and check what's on the screen. If the MCP reports that WebKit is missing, call its `browser_install` tool.
3. For every visible change that has **no** changed baseline, take a screenshot with `browser_take_screenshot` (it saves under `target/playwright-mcp/`). Copy each one you'll use to `target/pr-shots/adhoc-<n>-<what>.png`. These are for looking at, never baselines.
4. Note each case you did, with its fixture and steps, for Testing. Stop the server when you're done.

## 5. Fill in the template

Read `.github/pull_request_template.md` and write the body to `target/pr-shots/body.md`, keeping its sections in order and dropping the HTML comments:

- `Closes #<n>`.
- **What** and **Why**: at most 2 sentences each, ideally 1.
- **Screenshots**: the `pr-shots` markdown if any baseline changed, and/or an `### Ad hoc (not baselines)` part with each image (`![what](./adhoc-1-what.png)`), its fixture and its steps. If nothing visible changed, the single line `No UI change`. Never leave it empty.
- **Details**, inside `<details><summary>Details</summary>`: terse bullets covering the approach and alternatives rejected, decisions the issue didn't cover, new migrations, routes and components, ADR and map links, and follow-ups.
- **Testing**: a task list. `- [x] 🤖 …` for each case from step 4, and `- [ ] …` for anything left for a human. When a human reports doing a case, tick it as `- [x] 🫀 …` with what they found; never tick a human case with 🤖. When the UI changed, at least one case is 🤖. Automated checks never go here.

Images are referenced as `./<file>`. `gh` resolves them relative to the body file's directory and swaps in the uploaded assets.

## 6. Create the PR

Push the branch, then:

- **Base `main`:** `gh pr create --base main --assignee @me --title "<title>" --body-file target/pr-shots/body.md <--attach arguments>`.
- **Stacked:** `gh stack submit --auto` creates the PRs with their bases set. Then set this layer's title, body and assignee: `gh pr edit <number> --add-assignee @me --title "<title>" --body-file target/pr-shots/body.md <--attach arguments>`.

`@me` is whoever `gh` is logged in as: the human the work is for. If the issue isn't assigned to them yet, assign it too: `gh issue edit <n> --add-assignee @me`.

The `--attach` arguments are the ones `pr-shots` printed, plus one `--attach target/pr-shots/adhoc-….png` per ad hoc image. The title is a short imperative summary, not the issue's title copied.

## 7. Read back

Read the PR back with `gh pr view <number> --json body,assignees` and check:

- it is assigned to the `gh` user (`gh api user --jq .login`);

- no `](./` is left: every attachment became an uploaded image;
- Screenshots has at least one image or says `No UI change`;
- What and Why are each at most 2 sentences;
- Testing has at least one `- [x] 🤖` case when the UI changed;
- `Closes #<n>` is there.

If a check fails, fix the body with `gh pr edit` and read it back again. Don't just report the problem. Finish by giving the user the PR's URL.

## Update mode

For a branch that already has an open PR, after UI changes:

1. Do step 1, then rerun steps 3 and 4 against the PR's base (`baseRefName`).
2. Replace only the Screenshots section: take the current body, swap everything between `## Screenshots` and the next section (`<details>` or `## `) for the new content, and keep every other section as it is, hand edits included. Write it to `target/pr-shots/body.md` and run `gh pr edit <number> --body-file target/pr-shots/body.md <--attach arguments>`. GitHub's edit history keeps the old version.
3. Do step 7.

**In a stack, after a lower layer changed:**

1. Run `gh stack rebase`. Resolve any conflicts and continue with `gh stack rebase --continue`, then run `cargo xtask check` on each rebased layer.
2. Run `gh stack submit --auto` to push every layer.
3. List the layers with `gh stack view --json`. For each layer above the one that changed, check it out, rerun `cargo xtask pr-shots --base <that layer's base>`, and refresh its Screenshots as in step 2 above, then read it back.
