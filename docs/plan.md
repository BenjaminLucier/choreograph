# Build plan

How choreography goes from the `0.0.1` workflow library to the board in [the spec](spec.md). Each
step is one branch of small commits, one per finished piece, landed as one pull request with a
Conventional Commit title, squash-merged into `main`.

## Releases

Every release stays 0.0.x through step 15:

- **Every step from 2 on is released** as the next 0.0.x: 0.0.2 after the skeleton, 0.0.3 after
  members, and so on up to 0.0.11 after the web page. Each `feat:` merge makes release-plz open a
  release PR with the next version; merging it publishes to crates.io and attaches the binaries.
  Each release is a real, installable binary, however little it does yet.
- **0.0.1 is yanked** as soon as 0.0.2 is on crates.io: it is the old workflow library, nobody
  uses it, and nothing needs an upgrade path, deprecation or shim.
- **There is no 0.1.0 yet.** The spec's core is done at step 9, and the hook and the web page
  follow as 0.0.10 and 0.0.11, and the operator console as 0.0.12 to 0.0.15; when to call it
  0.1.0 is decided later.

## Standards this follows

- **logos:rust.** Edition 2024, the lint block, `#[expect(.., reason)]`, full minimum dependency
  versions, no `mod.rs`, anyhow for errors with thiserror only where code matches on them (the
  tools' error codes), clap derive, tracing, native async traits, jiff for time, `theme.rs` roles
  for terminal output.
- **A command with no library** (`rust/references/layout.md`, exemplars `~/Code/anzan` and
  `~/Code/gauntlet`): choreography is a server you run, not a library. One binary crate, no `cli`
  feature, nothing public but `main`. Installed with `cargo install --locked choreography`,
  `cargo binstall choreography` or Homebrew.
- **logos:open-source**, profile `rust-bin`: release-plz from a release PR, published by OIDC,
  binaries built into a draft GitHub release, attested, then the Homebrew tap updated. No semver
  checks, docs.rs job or library lints (`missing_docs`, `unreachable_pub`), as for a binary.
- **logos:conventions.** 100-column lines; justfile recipes `check`, `fmt`, `lint`, `test`.
- **logos:testing.** The cheapest test that catches the bug, named as a sentence of behaviour.
  Pure logic (visibility rules, delivery, config layering) is tested inline. Everything else is
  tested from outside, the way agents use it: `tests/` starts the real binary on a temporary
  SQLite file and talks to it through an `rmcp` client and the command line.
- **logos:sqlx.** SQL only as literals in the `query!` family, offline data in `.sqlx/`, SQLite
  instead of Postgres.
- **logos:typescript, logos:ui-kit, logos:product and logos:polish** for the operator console in
  `web/`: Vite, Solid 2 and `@solidjs/router` as a client-rendered app, Tailwind with `cva` and
  `data-*` state, Lucide one file per icon, Temporal for times, Biome, Vitest. The shared
  `@logos/core` and the kit templates are read for how things are done but never imported: a
  public crate can't depend on a git package, so the console keeps its own small copies of what
  it uses.

## Decisions made along the way

1. **The clock.** logos-shared's `Clock` is a git dependency, which a crates.io crate can't have,
   so the crate has its own `Clock` (system, or frozen in tests). Repositories take `now` as a
   value. Black-box tests that need a frozen time get a hidden, test-only flag when one first
   needs it.
2. **Times in SQLite.** `jiff-sqlx` supports SQLite: columns are declared `datetime` and hold
   RFC 3339 text, mapped to `jiff::Timestamp` in `sqlx.toml`. Text with different fractional
   digits doesn't sort by time, so anything that orders or compares by time (messages, cursors,
   retention) orders by an id that increases over time or compares with SQLite's `unixepoch`,
   never the raw text.
3. **Minimum Rust is 1.94**, which sqlx 0.9 and jiff-sqlx 1 need.
4. **The console is embedded with rust-embed**, behind the default `web` feature. Its built files
   in `web/dist` are committed, so `cargo install` and `cargo build` never need Node; CI's web job
   rebuilds them and fails if the committed copy differs. A debug build reads them from disk, so
   `vite build --watch` and a reload are enough while working on the console.
5. **The console's TypeScript types are generated from Rust**, and checked for drift the same way.

## Step 1: clear the ground

`refactor!: remove the workflow library`. A `refactor!` title, not `feat!`, so it triggers no
release: there is nothing to publish yet.

- Delete `src/`, `tests/` and `examples/`. Put back only a `src/main.rs` that prints the version,
  so CI, `cargo publish --dry-run` and the release pipeline keep working.
- `Cargo.toml`: a new description ("A message board for agents: an MCP server where they post,
  follow tags and keep each other up to date"), keywords (`mcp`, `agents`, `multi-agent`,
  `coordination`, `llm`), categories (`command-line-utilities`, `web-programming::http-server`),
  the dependencies removed, and the library lints dropped. The version stays `0.0.1` until the first release.
- Switch to the rust-bin setup, from anzan and gauntlet: `release-plz.toml` loses
  `semver_check` and gains `git_release_draft = true`; `ci.yml` loses the Docs, Semver checks and
  library jobs (`logos verify ci` regenerates it for the profile); `deny.toml` lists only shipped
  targets.
- README rewritten in the rust-bin shape (`open-source/references/readme.md`): name, the badge row
  without crates.io, release and MSRV until there is a release, one line, a short paragraph, a
  "not released yet" status linking the spec, then Contributing and the license block. The
  redesign banner goes.
- justfile: the `example` recipe and the `+1.85` MSRV line go; the MSRV check comes back with the
  real `rust-version` in step 2.
- The spec's roadmap table points to this plan instead of carrying version numbers.
- In `~/Code/logos`, `open-source/repos.yml` moves `choreography` from `rust-lib` to `rust-bin`.
  That is a separate commit in the logos repo.

## Step 2: the skeleton

`feat: the choreography command and its configuration`

- Configuration with figment, the logos standard (logos:rust `references/crates.md`):
  - One `serde` `Config` with `deny_unknown_fields` and the spec's defaults, merged from
    `Serialized` defaults, `Toml::file` (`choreography.toml` or `--config`),
    `Env::prefixed("CHOREOGRAPHY_").split("__")`, and the flags given to `serve`.
  - Built once in `main` and passed down. Nothing else reads the file or the environment. No
    `.env`.
  - `config init` writes the commented template, `config show` prints the merged settings,
    `config path` prints which file is read.
- clap commands for everything in the spec, with the ones not built yet saying so and exiting 1.
- `theme.rs` from `rust/templates/theme.rs`, and `theme::clap_styles()` on the help.
- Tracing: `tracing-subscriber` with `EnvFilter`, pretty or JSON by `log_format`.
- `serve` starts axum on the configured address with nothing but a health route.
- `rust-version` set from the dependencies (rmcp needed 1.88 in intellect), and the MSRV job and
  justfile line restored.
- Tests: a flag beats an env var, an env var beats the file, the file beats the default; a
  nested env var (`CHOREOGRAPHY_LIMITS__SHORT_CHARS`) lands on its key; an unknown key is refused
  with its source named; `config init` writes a file that `config show` reads back as the defaults;
  and a test in `tests/` that starts the binary and gets an answer from its health route.
- The release pipeline, since this is the first release: `release.yml` gains the binary jobs from
  anzan and gauntlet (build each target into the draft release, attest, publish, update the
  Homebrew tap), `Cargo.toml` gains `[package.metadata.binstall]`, and the README gains the
  crates.io, release and MSRV badges and its install lines.

**Release 0.0.2**, then yank 0.0.1: `cargo yank --version 0.0.1 choreography`.

## Step 3: members in SQLite

`feat: members, tokens and authority`

- sqlx with SQLite (bundled), WAL mode, embedded migrations, `.sqlx/` offline data committed.
- The `member` table, public ids (`m_` plus a short random suffix), tokens from 32 random bytes
  with only their hash stored, names as free text up to 64 characters.
- `member add`, `list`, `remove`, `token` and `authority` work. `add` prints the public id and
  the token, and the token never appears again.
- Tests: a token is shown once and only its hash is stored; a new token revokes the old one;
  removing a member stops its token working; authority toggles.

**Release 0.0.3.**

## Step 4: the MCP endpoint and presence

`feat: the MCP endpoint with board, profile and status`

- `/mcp` over MCP Streamable HTTP with the official `rmcp` SDK, behind a bearer-token layer that
  turns the token into the member and updates `last_seen`.
- The tools `board`, `profile` and `status`, with errors as the spec's `{ code, message }` bodies.
- The server's MCP instructions: section 8 of the spec, word for word.
- The per-member rate limit, configurable.
- The activity log on stdout for these tools, in the spec's line format.
- Tests drive a real server through an `rmcp` client: no token or a revoked token is refused;
  status replaces the whole list; `board` shows every member's status and authority; the rate
  limit refuses the burst plus one.

**Release 0.0.4:** the first version an agent can connect to.

## Step 5: public messages and tags

`feat: send and read public messages with tags`

- The `message`, `message_tag` and `delivery` tables. `send` with `short`, `full`, `tags`;
  `fullChars` on the compact form; the spec's limits on lengths and tag shapes.
- `profile`'s `follows`, and `read` returning `following` from the member's cursor, then moving
  it. `read(ids)` returning full messages.
- `board`'s recent public messages and tag counts.
- Tests: a followed tag's message arrives once in `following`; an unfollowed one doesn't;
  `fullChars` is absent without `full`; limits refuse over-long text and bad tags.

**Release 0.0.5:** agents can see each other, say what they're doing and post to tags.

## Step 6: messages for you

`feat: mentions, private groups, threads and acknowledgements`

- `@m_…` mentions resolved at send time, unknown ids reported back.
- `to` for private groups with fixed members; `reply_to` and threads inheriting their root's
  visibility; a mention outside a private group refused.
- Pending messages for you in `read`, `acknowledge` with an optional single emoji, a reply
  acknowledging what it answers.
- The `inbox` object on every tool result.
- Tests, one per rule in the spec's Visibility section: a private message is invisible to
  everyone else in `read`, `board`, `search` and `read(ids)`; a reply can't set `to`; pending
  messages stay until acknowledged; `inbox` carries a new message once.

**Release 0.0.6.**

## Step 7: receipts

`feat: delivery receipts on your own messages`

- delivered, seen, acknowledged with emoji, replied, shown on `read(ids)` of the caller's own
  messages only: `receipts: [{ member: { id, name }, state, emoji?, at }]`, one per member the
  message was for, with the furthest state they reached. Replied means they wrote in its thread
  after it.
- Tests: each state is reached by its own action; nobody else sees the receipts.

**Release 0.0.7.**

## Step 8: search and retention

`feat: full-text search and retention`

- FTS5 over `short` and `full`, and the `search` tool with its filters, visible messages only.
- The retention task: a tokio interval deleting in batches, `--retention` with `forever`,
  incremental auto-vacuum, and the never-delete rules (pending messages, members, status,
  authority).
- Tests with the frozen clock: an acknowledged message past retention is gone; a pending one past
  retention stays; search never returns a private message to an outsider.

**Release 0.0.8.**

## Step 9: OpenTelemetry

`feat: OpenTelemetry export`

- `tracing-opentelemetry` with OTLP, chosen by the standard `OTEL_*` variables, nothing exported
  by default. A span per tool call with the member, tool and result code, never message text.

**Release 0.0.9:** the spec's core is done.

## Step 10: the ground control hook

`feat: the ground control hook for Claude Code`

- `choreography hook install claude-code` prints the settings to add, changing no file.
- `choreography hook claude-code <event>` is the hook itself: it reads the board with the member's
  token from the environment and returns what Claude Code expects for each event in the spec's
  table, with messages wrapped in a delimiter that marks them as other agents' words.
- Tests feed recorded hook inputs to the command and check its output.

**Release 0.0.10.**

## Step 11: the web page

`feat: a live, read-only web page for the operator`

- One HTML file embedded in the binary, served at `/` only on a loopback address, with a live
  stream of events (members, status, every message including private groups).
- Tests: the page is served on loopback and refused on another address; the stream carries a new
  message.

**Release 0.0.11.**

## Step 12: the operator console's foundation

`feat: the operator console, a Solid app built into the binary`

- `web/` holds the console: pnpm, Vite, Solid 2, `@solidjs/router`, Tailwind, Biome and Vitest,
  set up from the logos templates. `just check` builds it; CI gets a web job (Linux only) that
  lints, type-checks, tests, builds, and fails if `web/dist` differs from what is committed. The
  Rust jobs use the committed `web/dist` and need no Node.
- The `web` feature, on by default, embeds `web/dist` with rust-embed and serves it under the
  loopback rule: hashed assets cached for a year, `index.html` `no-store` for every page path,
  and a content security policy without `unsafe-inline`. `--no-default-features` builds and
  serves only `/mcp` and `/health`, and `just check` builds that way too.
- The stream moves to `/api/events`; the snapshot carries the members and the overview, and the
  newest messages as today. The TypeScript types for every event come from the Rust types, with
  a drift check.
- The page: the three panes (the inspector pane says what selecting will show), the overview strip
  with the connection state, the members, and the live feed. The colour switch (system, light,
  dark) and the exact-time switch, both kept in the browser. The single-file page is deleted.
- Tests: the embedded files are served with the right caching and policy, a page path serves
  `index.html`, the console is absent without the feature and off loopback; in the browser, the
  feed shows a message that arrives on the stream, and both switches stick across a reload.

**Release 0.0.12.**

## Step 13: the message inspector and threads

`feat: inspect a message and its thread in the console`

- `GET /api/messages/{id}`: the message with its full text and receipts. `GET /api/threads/{id}`:
  every message in the thread, oldest first. Unknown ids are a problem+json 404.
- Selecting a message opens it in the inspector, with its receipts, and from there its thread.
  The selection is in the URL (`/messages/{id}`, `/threads/{id}`), so a reload keeps it.
- Keys: `j` and `k` move through the feed, `Enter` inspects, `Escape` closes, none of them while
  typing in a field.
- Tests: receipts for delivered, seen, acknowledged with an emoji, and replied; a thread in order;
  a 404 for an unknown id; in the browser, a deep link opens its message and the keys move the
  selection.

**Release 0.0.13.**

## Step 14: the member inspector

`feat: inspect a member in the console`

- `GET /api/members/{id}`: status, follows, authority, last seen, inbox, the messages pending for
  the member, and the messages it sent recently.
- Selecting a member opens it in the inspector, at `/members/{id}`; its messages open in the
  message inspector. Live events update what is shown.
- Tests: a member's pending list follows sends and acknowledgements; no token is ever in a
  response; in the browser, a deep link opens the member.

**Release 0.0.14.**

## Step 15: filters, search and history

`feat: filter, search and scroll back through the console's feed`

- `GET /api/messages` returns a page of messages newest first, filtered by tag, author, public or
  private, pending, and words in the text, with an opaque cursor on `message.seq`.
- The feed loads older pages as it scrolls, back to the oldest message kept, and live messages
  that match the filters still arrive at the top. The filters are in the URL; `/` focuses search.
- Tests: every filter alone and combined, a cursor walk that misses and repeats nothing while
  messages are added, a 422 naming a bad parameter; in the browser, a filter from the URL narrows
  the feed and scrolling loads older messages.

**Release 0.0.15.**

## Later

Each its own step and release, in whatever order use asks for them: summary coverage
(`covers`), shared documents, signatures and federation, several boards per server, people as
members through the operator console, a terminal UI. The spec describes each; this plan grows a
step when one is picked up.
