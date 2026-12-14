# mcpmem

**Persistent memory, a knowledge graph, code intelligence, and semantic search for LLM agents — in a single ~Rust binary backed by one embedded SQLite file.**

[![crates.io](https://img.shields.io/crates/v/mcpmem.svg)](https://crates.io/crates/mcpmem)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![MCP](https://img.shields.io/badge/MCP-2025--11--25-purple.svg)](https://modelcontextprotocol.io)

`mcpmem` is a [Model Context Protocol](https://modelcontextprotocol.io) server that gives
your agent a long-term brain. It remembers **entities, relations, and observations** in a
queryable **knowledge graph**, indexes your **codebase** with tree-sitter, and serves
**vector / hybrid semantic search** — all from one file, with no database to run, no service to
deploy, and no telemetry.

Drop it into Claude Desktop, Claude Code, or any MCP client and your agent stops forgetting.

The public landing page lives in `site/` and publishes to GitHub Pages on every push to
`main` that touches it (see [site/README.md](site/README.md)).

---

## Why mcpmem

- 🧠 **Real memory, not a scratchpad.** A typed knowledge graph — entities, directed relations,
  and free-form observations — with FTS5 full-text search and graph traversal (paths, neighbors,
  subgraphs, centrality). Survives restarts; portable as SQLite files (one per
  [workspace](#workspaces-isolated-knowledge-graphs)).
- ⚡ **Fast and embedded.** Pure Rust on SQLite in WAL mode. Microsecond reads,
  batched writes, no external services, no network round-trips, no daemons.
- 🔎 **Semantic + hybrid search.** With the `indexer` feature and a serving
  profile, the server embeds entity, observation and relation chunks by itself,
  then fuses vector similarity with full-text relevance and graph centrality —
  semantic, hybrid and MMR retrieval included.
- 🗺️ **Code intelligence built in.** Point it at a repo and it parses **11 languages** with
  tree-sitter into a searchable symbol + call graph — then optionally embed symbols for
  meaning-based code search. A live, incremental, token-cheap map of your codebase.
- 🔌 **MCP-native and safe by default.** Speaks MCP `2025-11-25` over **stdio** and
  **Streamable HTTP** (with bearer-token auth and TLS). Tools are **opt-in by category**, so the
  server only ever exposes what you turn on.
- 🔐 **Its own OAuth 2.1 authorization server.** `--oidc-issuer` turns it on. A remote
  connector — Claude's custom connectors, ChatGPT's — discovers this server, registers itself,
  and sends its human to your OpenID Connect provider. The human approves a subset of scopes on
  a consent page, and the connector then calls tools under a token this server issued. The
  provider authenticates the human and nothing more.

---

```mermaid
flowchart TB
  Agent["Claude / LLM agent<br/>(Claude Desktop · Claude Code · any MCP client)"]
  Oidc["Your OpenID Connect provider<br/>authenticates the human — nothing more"]
  Embed["Embedding provider<br/>Ollama · OpenAI-compatible · Amazon Bedrock"]
  Hooks["Webhook receivers<br/>signed HTTPS · retries · dead-letter"]

  subgraph mem["mcpmem — one binary · SQLite per graph"]
    direction TB
    Tr["stdio · Streamable HTTP<br/>TLS + bearer-token auth"]
    Mcp["mcp role — MCP tool dispatch"]
    OAuth["OAuth 2.1 server — discovery · consent · tokens<br/>(--oidc-issuer)"]
    Idx["indexer role — embedding worker<br/>(--features indexer)"]
    Ext["extractor role — text + PDF extraction<br/>(--features extractor)"]
    Wbk["webhooks role — delivery outbox<br/>(--features webhooks)"]
    Gr["GraphHandle<br/>SQLite write path · read pool · FTS5"]
    Vc["VectorStore<br/>chunk snapshot · exact scan"]
    Cd["Code index — tree-sitter<br/>symbol + call graph · 11 languages"]
    Sql[("SQLite — WAL · 4 KB pages<br/>graph tables · *_fts · chunk_vector")]

    Tr --> Mcp
    Mcp --> Gr & Vc & Cd
    Gr & Vc & Cd --> Sql
    OAuth -.-> Tr
    Ext -.-> Gr
    Idx -.-> Vc
    Wbk -.-> Sql
  end

  Agent <--> Tr
  Agent -.-> OAuth
  OAuth -.-> Oidc
  Idx -.-> Embed
  Wbk -.-> Hooks
```

## Installation

```sh
cargo install mcpmem
```

That installs the `mcpmem` binary with the default features, `code` and `oauth`.

### Build features

The binary is modular. A feature that you do not compile is absent: its code is not linked, and
the runtime role that needs it refuses to start.

| Feature | Default | What it adds | Extra dependencies |
|---|---|---|---|
| `code` | **on** | tree-sitter parsing for 11 languages and the `code_*` tools | 12 tree-sitter grammars, `ignore`, `blake3`, `notify` |
| `oauth` | **on** | the OAuth 2.1 authorization server and the upstream OpenID Connect leg | `reqwest`, `url` |
| `ui` | **on** | the browser UI at `/ui`: a built React bundle embedded into the binary, served by the `/ui/api/*` adapters | none — the feature adds no dependency, so a graph-only build stays free of HTTP clients |
| `indexer` | off | the `indexer` role — a durable embedding worker with Ollama and OpenAI-compatible providers | `mcpmem-indexer`, `reqwest` |
| `extractor` | off | the `extractor` role — durable text and PDF extraction. Implies `indexer`; PDF rendering also needs external Poppler commands at runtime | `mcpmem-extractor`, Poppler (`pdfinfo`, `pdftoppm`) on the extractor host |
| `webhooks` | off | the `webhooks` role and the delivery outbox. Read the limitation below first | `mcpmem-webhook` |

These commands are identical in Bash and fish:

```sh
cargo install mcpmem                                      # default: code + oauth + ui
cargo install mcpmem --features indexer                   # embedding worker
cargo install mcpmem --features extractor                 # extraction + indexer
cargo install mcpmem --features extractor,webhooks
cargo install mcpmem --features bedrock                   # implies indexer
cargo install mcpmem --features extractor,webhooks,bedrock # all features
cargo install mcpmem --no-default-features                # lean graph-only binary
cargo install mcpmem --no-default-features --features oauth
cargo install mcpmem --no-default-features --features ui
```

A `--no-default-features` build carries no tree-sitter grammars, no HTTP client and no browser
UI, and it **refuses `--oidc-issuer` and `--ui true` at startup** rather than serve half an
authorization server or a missing UI. Add `--features oauth` back when a lean build still needs
the OAuth endpoints, or `--features ui` when it needs the web UI. CI asserts that the
graph-only build links neither an HTTP client nor an AWS client.

`--features extractor,webhooks,bedrock` is every feature this crate has: `code`, `oauth` and
`ui` are already on by default, and `extractor` pulls `indexer` with it. CI
compiles and lints the full set on every push.

Prebuilt binaries are attached to every GitHub release, one per target:
`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin`
and `x86_64-apple-darwin`. The release workflow builds them with
`--all-features`, so each binary already contains the whole feature matrix —
`code`, `oauth`, `ui`, `indexer`, `extractor`, `webhooks` and `bedrock`. Nothing more
to select at install time: what runs is decided at runtime by `roles`, the
`--enable-*` categories and the `[oauth]` / `[indexer]` / `[ocr]` /
`[webhooks]` configuration, never by the binary. PDF extraction still needs
Poppler installed separately on its host.

`cargo binstall mcpmem` downloads that same artifact for your platform in one
command. It is the recommended path when you need `indexer`, `extractor` or
`webhooks`, because those features are not enabled by default:

```sh
# Identical in Bash and fish.
cargo binstall mcpmem
```

The archive contains every binary the crate declares — the `mcpmem` server,
the `mcpmem-maintenance` operator tool and the `bench` benchmark — because
binstall validates the archive against that set. Downloading by hand works too;
extract `mcpmem` and ignore the rest:

These commands are identical in Bash and fish:

```sh
curl -fL -o mcpmem.tar.gz \
  "https://github.com/abankowski/mcpmem/releases/download/v2.1.0/mcpmem-v2.1.0-x86_64-unknown-linux-gnu.tar.gz"
tar -xzf mcpmem.tar.gz && sudo mv mcpmem /usr/local/bin/
```

`cargo install mcpmem` stays an option, with one difference that matters for
`indexer`, `extractor` and `webhooks`: it recompiles from crates.io, which ships
source only, with the **default** features (`code`, `oauth`, `ui`) unless you
name more. A default build has no indexer, extractor or webhook worker, and their
roles refuse to start — pass `--features extractor,webhooks` explicitly when
you install from source and need both workers.

To build from a clone instead of crates.io (identical in Bash and fish):

```sh
git clone https://github.com/abankowski/mcpmem && cd mcpmem
cargo build --release --features indexer   # one extra feature
cargo build --release --all-features       # everything on
# the binary lands in target/release/mcpmem
```

## Docker images

Image publication starts with the next release. No `mcpmem` image is published
before that release. The release will publish the same multi-platform image to:

- `ghcr.io/abankowski/mcpmem`
- `docker.io/abankowski/mcpmem`

Both registries will support `linux/amd64` and `linux/arm64`. Every release
will have an immutable `<major>.<minor>.<patch>` tag. Stable releases will
also update `<major>.<minor>` and `latest`. A prerelease will not update either
floating tag.

The image will include all Cargo features, the embedded browser UI, Poppler,
and CA certificates. It will not include a reverse proxy, a certificate
authority client, a secret, or a Docker `VOLUME`.

### Direct TLS

Use the direct-TLS configuration with a bearer-token file, a certificate, and
a private key. The default configuration reads all three from mounts and fails
at startup when a needed mount is absent. It never starts an unauthenticated
HTTP server.

Before the first start, create the host paths and copy the supplied
configuration. These commands are identical in Bash and fish:

```sh
mkdir -p data config tls secrets
cp docker/config/mcpmem.toml config/mcpmem.toml
sudo chown 10001:10001 data
```

Put the certificate at `tls/tls.crt`, its key at `tls/tls.key`, and the bearer
token in `secrets/mcpmem-auth-token`. The image runs as the fixed non-root UID
and GID `10001`. A bind-mounted `data` directory must be writable by that UID.
Use a named Docker volume when Docker should manage the directory owner.

Set the token and private-key file owner to `10001:10001`. Set their mode to
`0400`. These commands are identical in Bash and fish:

```sh
sudo chown 10001:10001 tls/tls.key secrets/mcpmem-auth-token
sudo chmod 0400 tls/tls.key secrets/mcpmem-auth-token
```

Compose `file:` secrets retain the host owner and mode. Compose ignores secret
`uid`, `gid`, and `mode` fields. This host-file contract lets UID `10001` read
the token and private key without wider access.

After the next release, run a versioned direct-TLS image. This command is
identical in Bash and fish:

```sh
docker run --rm --name mcpmem \
  --publish 8443:8080 \
  --read-only \
  --tmpfs /tmp:rw,nosuid,nodev,noexec \
  --cap-drop=ALL \
  --security-opt no-new-privileges:true \
  --mount type=bind,src="$PWD/data",dst=/var/lib/mcpmem \
  --mount type=bind,src="$PWD/config/mcpmem.toml",dst=/etc/mcpmem/mcpmem.toml,readonly \
  --mount type=bind,src="$PWD/tls/tls.crt",dst=/etc/mcpmem/tls/tls.crt,readonly \
  --mount type=bind,src="$PWD/tls/tls.key",dst=/etc/mcpmem/tls/tls.key,readonly \
  --mount type=bind,src="$PWD/secrets/mcpmem-auth-token",dst=/run/secrets/mcpmem-auth-token,readonly \
  ghcr.io/abankowski/mcpmem:<major>.<minor>.<patch>
```

Mount the complete `/var/lib/mcpmem` directory. Do not mount only
`memory.mcpmem`: the workspace registry and workspace graph files use the
same directory. On a fresh data mount, the supplied configuration assigns the
legacy workspace and default to `machine:static`, the bearer-token identity.
Mount a replacement TOML file before the first start when another identity must
own it.

The following external paths are available to an operator:

| Purpose | Container path | Access |
| --- | --- | --- |
| Durable data | `/var/lib/mcpmem` | Read-write |
| Configuration | `/etc/mcpmem/mcpmem.toml` | Read-only |
| TLS certificate | `/etc/mcpmem/tls/tls.crt` | Read-only |
| TLS key | `/etc/mcpmem/tls/tls.key` | Read-only |
| Bearer token | `/run/secrets/mcpmem-auth-token` | Read-only |
| OAuth principals | `/etc/mcpmem/principals.json` | Read-only |
| OAuth, indexer, OCR, and webhook keys | `/run/secrets/*` | Read-only |

The Compose example uses the same direct-TLS interface. Run Compose with the
repository root as the project directory. Set the image after the next release:

```bash
MCPMEM_IMAGE=ghcr.io/abankowski/mcpmem:<major>.<minor>.<patch> \
  docker compose --project-directory . -f docker/compose.yaml up
```

```fish
env MCPMEM_IMAGE=ghcr.io/abankowski/mcpmem:<major>.<minor>.<patch> \
  docker compose --project-directory . -f docker/compose.yaml up
```

### Reverse proxy

The image does not supply a proxy. An operator who uses a reverse proxy for TLS
must use `docker/config/reverse-proxy.toml` as the replacement configuration.
Put the application on an internal-only network where only the proxy can reach
it. Configure the proxy to replace `X-Forwarded-For` with the client address.
Do not append a client-supplied value.

The reverse-proxy configuration enables `oauth.trust-forwarded-proto`. Before
use, copy it to `config/mcpmem.toml`, set its OAuth values, and write valid
OAuth principals to `config/principals.json`. This file must be mounted for
startup. See [the OAuth deployment runbook](docs/runbooks/oauth-deployment.md)
for its content. It still needs the read-only bearer-token mount. Do not use
this configuration for a direct public container port.

```sh
# Identical in Bash and fish.
mkdir -p config
cp docker/config/reverse-proxy.toml config/mcpmem.toml
```

Run this command instead of the direct-TLS command when a reverse proxy ends
TLS. This command is identical in Bash and fish:

```sh
docker run --rm --name mcpmem \
  --network internal \
  --read-only \
  --tmpfs /tmp:rw,nosuid,nodev,noexec \
  --cap-drop=ALL \
  --security-opt no-new-privileges:true \
  --mount type=bind,src="$PWD/data",dst=/var/lib/mcpmem \
  --mount type=bind,src="$PWD/config/mcpmem.toml",dst=/etc/mcpmem/mcpmem.toml,readonly \
  --mount type=bind,src="$PWD/config/principals.json",dst=/etc/mcpmem/principals.json,readonly \
  --mount type=bind,src="$PWD/secrets/mcpmem-auth-token",dst=/run/secrets/mcpmem-auth-token,readonly \
  ghcr.io/abankowski/mcpmem:<major>.<minor>.<patch>
```

## Runtime roles

One process runs the MCP server, a background worker, or any compiled combination. `--role`
takes a comma-separated list and may be repeated. Without the flag the process runs `mcp`
alone, which is what every earlier version did.

| Role | Cargo feature | What it runs |
|---|---|---|
| `mcp` | always compiled | the stdio or HTTP MCP transport |
| `indexer` | `indexer` | the embedding worker: polls the index-job queue every 250 ms, then republishes the vector snapshot |
| `extractor` | `extractor` | reads queued attachments from workspace graph files; extracts text or renders and OCRs PDF pages |
| `webhooks` | `webhooks` | the delivery outbox poller |
```sh

# Identical in Bash and fish.
mcpmem                                   # the mcp role alone
mcpmem --role mcp,indexer                # server and worker in one process
mcpmem --role mcp,indexer,extractor      # server and both attachment workers in one process
mcpmem --role extractor                  # extraction beside a separate MCP server
mcpmem --role indexer                    # the embedding worker beside a separate server
```
Both deployment shapes use the same binary. There is no separate worker
program, and a worker-only process still opens the graph and the vector store.

If attachment tools are enabled without the local `extractor` role, startup
warns that another extractor process must run. The warning does not prove
that a remote worker exists. Uploads still succeed and stay `uploaded` until
an extractor process opens the same workspace graph.

A wrong selection fails at startup. None of these is a silent no-op:

| Mistake | Message |
|---|---|
| the role's feature is not compiled | `Invalid params: runtime role 'indexer' was selected but its Cargo feature is not compiled` |
| a repeated role | `Invalid params: runtime role 'mcp' was selected more than once` |
| an empty list | `Invalid params: at least one runtime role is required` |
| an empty element, as in `--role mcp,,indexer` | `Invalid params: runtime role names cannot be empty` |
| an unknown name | `Invalid params: unknown runtime role 'foo'` |

**The first role to settle ends the process.** The supervisor stops every other role as soon as
one returns or fails, so a dead worker never leaves a half-running server. A failed indexer poll
therefore takes a co-hosted MCP transport down with it. Run the process under something that
restarts it: systemd `Restart=on-failure`, or a container restart policy.

### Run as a user service on Ubuntu or Debian

With systemd running for your user, you can start mcpmem now and enable it for
future logins without sudo. Install the binary somewhere permanent first. From
the directory where you want mcpmem to resolve relative paths, save a config
such as `mcpmem.toml`:

```toml
[server]
transport = "http"
bind = "127.0.0.1:8080"

[security]
auth-token-file = "bearer-token"

[tools]
graph-read = true
graph-write = true
```

Place your private, nonempty bearer token in `bearer-token`, readable only by
your account. With this config, point your MCP client at
`http://127.0.0.1:8080/mcp` and use that token. The following commands are
identical in Bash and fish:

```sh
mcpmem service install --config ./mcpmem.toml
mcpmem service status
journalctl --user -u mcpmem.service -f
```

`mcpmem service status` is read-only. It exits successfully when the user
manager has loaded the mcpmem-installed unit, the unit is enabled for future
logins, the service is running, and systemd has no pending unit-file reload.
An unhealthy or missing installation returns a nonzero exit code with a diagnostic.

For an MCP server, use HTTP transport. The usual stdio transport needs a
client attached to the process. Worker-only configurations can also run as
services. You can omit `--config` if `MCP_MEMORY_CONFIG` names the file.

The unit lives in `~/.config/systemd/user/mcpmem.service` (or under
`$XDG_CONFIG_HOME/systemd/user/` if set). It records the executable,
configuration path and working directory.
Run the install command again if you move them. After editing the TOML,
run `mcpmem service restart` (Bash and fish). Restart uses the installed unit
and preserves its enablement setting. Supply any required environment
variables to the user service manager or through a systemd drop-in. Installation
also validates the config in your current shell. If you use a bearer token from
the environment, make it available to both the installer and the service.
For service across logouts and at boot, your account needs systemd *lingering* enabled.
Check with `loginctl show-user "$USER" --property=Linger` (Bash and fish).

To stop the service, disable future starts and remove the unit, run
`mcpmem service uninstall` (Bash and fish). Your config, token and memory
database stay in place.

### Configuring the embedding worker

The provider comes from the environment, or from the `[indexer]` section of the configuration
file. The server reads both once at startup. An environment variable wins field by field, so a
variable overrides only the key it names. `--role` selects the worker; these settings tell it
which model service to call.

| Setting | Provider kind | Notes |
|---|---|---|
| `MCP_MEMORY_OLLAMA_URL`, or `[indexer] ollama-url` | `ollama` | posts to `<url>/api/embed`. A URL carrying credentials is rejected |
| `MCP_MEMORY_OPENAI_URL` and `MCP_MEMORY_OPENAI_API_KEY`, or `[indexer] openai-url` and `[indexer] openai-api-key-file` | `openai`, `openai-compatible` | both must be set together, or startup fails |
| the standard AWS region and credential chain | `bedrock` | needs the `bedrock` feature. Titan Text Embeddings V2 only, with 256, 512 or 1024 dimensions |

Every provider request carries a 10-second deadline.

```fish
# fish
set -x MCP_MEMORY_OLLAMA_URL http://127.0.0.1:11434
mcpmem --role mcp,indexer --enable-all
```

```bash
# Bash
export MCP_MEMORY_OLLAMA_URL=http://127.0.0.1:11434
mcpmem --role mcp,indexer --enable-all
```

### Turning automatic embedding on

Name a provider, a model and a dimension, and the server embeds every entity,
observation and relation by itself:

```toml
[indexer]
ollama-url = "http://127.0.0.1:11434"
provider = "ollama"
model = "nomic-embed-text"
dimensions = 768
# normalization = "l2"     # the default
# metric = "cosine"        # the default
```

Those three keys are the **vector-space contract**: the profile the store serves. On startup the
server compares them against the profile already in the database, by fingerprint, so an unchanged
file is a no-op. A change to any of the five starts a rebuild, which re-embeds every live entity
and every live relation as chunks; the old chunks keep serving until the new profile is complete.

> **The server owns every vector.** The 1.x client embedding tools —
> `vector_upsert_embedding`, `vector_delete_embedding`, `vector_batch_upsert`,
> `vector_get_embedding`, `vector_reindex`, `vector_recommend` — are removed in
> 2.0.0. There is no path that writes a vector except the indexer worker.
> Adopt a profile deliberately, not by accident.

Without those three keys there is no serving profile: the worker starts, polls every 250 ms and
finds nothing, the search tools answer from an empty snapshot, and `semantic_search` is hidden
from `tools/list`. The serving profile is what makes the store answer.

### Webhook delivery

The `webhooks` role delivers graph change events over HTTPS. Configure it in `[webhooks]`:

```toml
[server]
roles = ["mcp", "indexer", "webhooks"]

[webhooks]
# The only hostnames the worker will deliver to. Empty (the default) refuses
# every endpoint.
allowlist = ["hooks.example.com"]

# Largest event body the worker delivers, in bytes. The default is 1 MiB.
# An event whose full snapshot exceeds the cap dead-letters with the policy
# reason; raise it for an unusually large entity or relation.
# max-body-bytes = 1048576

# One signing key file per secret_ref. Read once at startup.
[webhooks.secrets]
"my-consumer" = "/etc/mcpmem/webhook-key"
```

Then register a subscription through the MCP tool `webhook_add_subscription` (an `endpoint`,
an allowlisted `https` hostname, and a `secretRef` that is exactly one name from the section
above). The worker resolves `secretRef` at delivery time; the field never holds key material.
An unknown name dead-letters the delivery. Delivery is signed with `X-Memory-Signature` over
`<timestamp>.<body>`, retried with backoff, and dead-lettered after eight attempts. Each event
carries the full before/after object — entity name, type, observations and kv attributes, or
the full relation — so a receiver learns exactly what changed, including what a delete removed.
The full contract is in [`crates/mcpmem-webhook/README.md`](crates/mcpmem-webhook/README.md).

> **Fail closed by default.** With no `[webhooks]` section, the role runs as an empty worker:
> nothing is delivered, no error is raised. An allowlisted host and a signing key are what make
> it act.

The section alone does not start delivery: the `webhooks` role must be in
`[server] roles`, or subscriptions are stored and nothing is delivered (the
server warns at startup and the admin UI shows the warning).

#### What the worker will and will not deliver to

The endpoint policy is DNS-verified before **every** delivery:

| Rule | Why |
|---|---|
| `https` on port 443 only | TLS is the transport, no exceptions |
| hostname, never an IP literal | the hostname is what the allowlist matches |
| the hostname must resolve to a **public** address | private, loopback, link-local, multicast and unspecified addresses are refused |
| no credentials and no fragment in the URL | nothing to leak into logs |

So Node-RED on `:1880` and n8n on `:5678` are unreachable directly: put a TLS
reverse proxy (Caddy, nginx, Traefik) or a tunnel in front of them, and put
the proxy's public hostname in the `allowlist`.

Strict by default: every resolved address must be public. An operator with
**split-horizon DNS** — a domain that is public on the internet but resolves
to a LAN address inside the network, reachable through a router hairpin — can
set `allow-private-addresses = true` in the `[webhooks]` section. The
allowlist, TLS, the per-attempt DNS pinning and the redirect refusal stay in
force; only the address-class check is skipped.

**Test a subscription from the admin UI.** Each subscription row has a
**Test** button (`POST /ui/api/webhooks/{id}/test`): it delivers one signed
test event through the same policy and signing the worker uses, and reports
the HTTP status and latency. The test event carries an `eventId` starting
with `test-` and origin `admin:webhook-test`, so a receiver can recognize
and ignore it. No outbox row is written and no delivery state changes.

**Observability.** The worker logs one line per delivery outcome: `info`
with the HTTP status when an event is delivered, `warn` on a retryable
status, a dead-letter, or a policy/secret discard (for example a host
outside the allowlist or an unconfigured `secretRef`), and `error` on a
transport failure, with the full cause chain — TCP, TLS, timeout — because
the reqwest headline `error sending request for url (...)` alone never
names the reason; a claimed delivery logs at `debug`. At startup it audits
every registered subscription against the delivery policy and logs `warn`
naming the reason when all deliveries would be rejected. The admin UI lists
the same subscriptions and flags when the `webhooks` role is not running, so
a stored subscription is never mistaken for a working one.

**Troubleshooting.** A `warn` line `secret: secret reference is not configured`
means a subscription names a signing key that `[webhooks.secrets]` does not
define, so the delivery is discarded. Registration rejects an unknown name
when the server has signing keys, and the admin UI marks the row; a
subscription created before the guard, or on a host without the section, still
fails at delivery. Fix the subscription to a configured name, or add the name
and restart the server.
#### Receiver recipe: Node-RED

1. **Expose Node-RED over HTTPS.** Behind Caddy, one Caddyfile line does it
   for a domain pointing at the machine:

   ```
   hooks.example.com  {
       reverse_proxy localhost:1880
   }
   ```

   The `/mcpmem` path on that domain is the endpoint.

2. **mcpmem side.** The example at the top of this section already matches:
   `allowlist = ["hooks.example.com"]`, one key file. Install
   `webhook-add-subscription` from the MCP client once, with
   `endpoint = "https://hooks.example.com/mcpmem"`,
   `secretRef = "my-consumer"`.

3. **The Node-RED flow.** One **HTTP in** node (`POST`, URL `/mcpmem`)
   with the **Do not parse request body** option on — otherwise Express
   parses the JSON into an object and the signature can never match — and
   one **function** node that verifies the signature before the flow
   continues:

   ```js
   const crypto = global.get('crypto') || require('crypto');
   const ts = parseInt(msg.headers['x-memory-timestamp'], 10);
   const received = msg.headers['x-memory-signature'];
   // msg.req.body is a Buffer: the exact request bytes the MAC covered.
   // With "Do not parse request body" off it is the parsed JSON object,
   // and HMAC over a re-serialized object never matches.
   const body = msg.req.body;

   // The MAC covers "<timestamp>.<body>". The worker signs at delivery
   // time, so a genuine delivery is never minutes old — this rejects
   // stale replays and header garbage alike.
   if (!Number.isFinite(ts) || Math.abs(Date.now() * 1000 - ts) > 5 * 60 * 1e6) {
     throw new Error('stale timestamp');
   }
   const expected = crypto
     .createHmac('sha256', process.env.WEBHOOK_KEY)
     .update(ts + '.')
     .update(body)
     .digest('hex');

   if (received.length !== expected.length ||
       !crypto.timingSafeEqual(Buffer.from(received, 'hex'), Buffer.from(expected, 'hex'))) {
     throw new Error('bad signature');
   }
   msg.payload = JSON.parse(body.toString('utf8')); // the event envelope
   return msg;
   ```

   Set `WEBHOOK_KEY` to the contents of your key file (or use a function-global
   read of it). A browser-simulated POST without the header now fails closed.

#### Receiver recipe: n8n

1. **Expose n8n over HTTPS.** Same idea as Node-RED — domain + reverse proxy
   (n8n listens on `:5678`):

   ```
   hooks.example.com  {
       reverse_proxy localhost:5678
   }
   ```

   In the **Webhook** node set **HTTP Method** to `POST` (the n8n default is
   `GET`, and the worker always sends POST) and give the node a fixed
   **Path**, for example `mcpmem`. Activate the workflow: the production URL
   `https://hooks.example.com/webhook/mcpmem` is registered only while the
   workflow is active, and the test URL (`/webhook-test/...`) is never
   registered persistently, so it cannot receive deliveries. Enable
   **Respond: using Respond to Webhook** if you want a 200 to the worker (the
   worker needs only a non-2xx to retry; the default response is fine). Add
   the **Raw Body** option as well: without it n8n hands the flow a parsed
   JSON object, and the signature check below can never match.

2. **mcpmem side.** Identical to the Node-RED recipe: same allowlist, and a
   `secretRef` that is exactly a name from `[webhooks.secrets]` — the sample
   above uses `"my-consumer"`. Point `webhook_add_subscription` at the full production URL
   from the node, `https://hooks.example.com/webhook/mcpmem`. The worker
   POSTs to exactly this URL, so the path matters: a bare hostname would
   deliver to n8n's root, which no webhook listens on.

3. **Verify the signature in the flow.** After the **Webhook** trigger, add
   a **Code node**:

   ```js
   const crypto = require('crypto');

   const item = $input.all()[0];
   const headers = item.json.headers;
   // With Raw Body on, n8n keeps the exact request bytes as base64 in
   // binary.data. item.json.body is the parsed object, and re-serializing
   // it changes whitespace and key order, so it can never verify.
   const rawBody = Buffer.from(item.binary.data.data, 'base64');
   const received = headers['x-memory-signature'] || '';
   const ts = parseInt(headers['x-memory-timestamp'], 10);

   // The MAC covers "<timestamp>.<body>". The worker signs at delivery
   // time, so a genuine delivery is never minutes old — this rejects
   // stale replays and header garbage alike.
   if (!Number.isFinite(ts) || Math.abs(Date.now() * 1000 - ts) > 5 * 60 * 1e6) {
     throw new Error('stale timestamp');
   }
   const expected = crypto
     .createHmac('sha256', 'exact-webhook-key-contents')
     .update(ts + '.')
     .update(rawBody)
     .digest('hex');

   if (received.length !== expected.length ||
       !crypto.timingSafeEqual(Buffer.from(received, 'hex'), Buffer.from(expected, 'hex'))) {
     throw new Error('bad signature');
   }
   return item;
   ```

   Paste your key file's contents where the example says. Self-hosted n8n
   denies `require('crypto')` by default: start it with
   `NODE_FUNCTION_ALLOW_BUILTIN=crypto`
   ([n8n docs](https://docs.n8n.io/hosting/configuration/configuration-examples/modules-in-code-node/));
   on n8n Cloud it is already allowed. With external Task Runners, set the
   variable on the Task Runner instead of the main container.
   `Idempotency-Key` (the event id) is in `headers['idempotency-key']` if
   you want cross-node deduplication too.

Both recipes make the same three decisions: get a public HTTPS URL, name it
in `allowlist`, and treat every unsigned POST as invalid. The signature is
an HMAC-SHA256 of `<X-Memory-Timestamp>.<body>` with your signing key, hex
and lowercase, so a receiver needs nothing but a header check: recompute
the MAC over the raw bytes, compare timing-safe, and reject a stale
timestamp. There is no fixed credential to steal, and a captured request
replayed later fails the freshness window. `Idempotency-Key` (the event id)
handles cross-node deduplication.

#### Sample payload and a spoofed-request test

A delivery body is a version 2 JSON envelope, bounded to 64 KiB, with no
observation content — the receiver reads the graph for entity state. A
`create` event looks exactly like this (save it as `body.json` for the test
below):

```json
{
  "version": 2,
  "eventId": "1c4f4e1e-8f6e-4a5b-9d2a-3f0a1b2c3d4e",
  "transactionId": "7a3e5c9f-2d4b-4e6a-8c1f-9b0a2c3d4e5f",
  "entityId": 42,
  "entityRevision": 3,
  "operation": "create",
  "occurredAtUs": 1789000000000000,
  "origin": "claude",
  "correlationId": "5f8a7c2e-9b4d-4f1a-8e6c-3d2b1a9f0e4d",
  "causationId": null,
  "hopCount": 0,
  "oldName": null,
  "newName": null
}
```

`oldName` and `newName` are non-null only for `rename` events; every other
operation carries nulls. You can paste this into an n8n test run or a
Node-RED **Inject** node to exercise a flow's shape — but the flows above
reject it until it is signed, which is the point. To hand-test the receiver
without mcpmem running, sign the exact file and POST it (Bash and fish are
identical):

```sh
ts=$(date +%s)000000                    # microseconds since the epoch, now
{ printf '%s.' "$ts"; cat body.json; } | openssl dgst -sha256 -hmac "$(cat /etc/mcpmem/webhook-key)" | awk '{print $2}'
```

Then send it with the computed signature in place of `<sig>`:

```sh
sig=<sig>
curl -sS -o /dev/null -w '%{http_code}\n' -X POST https://hooks.example.com/webhook/mcpmem \
  -H 'Content-Type: application/json' \
  -H "X-Memory-Timestamp: $ts" \
  -H "X-Memory-Signature: $sig" \
  --data-binary @body.json
```

A 2xx means the receiver accepted the signed event; anything else (or no
response at all) is the verification guard refusing it — the thrown error
names the reason in the receiver's log. The **Test** button on a
subscription row in the admin UI already does the whole signed round-trip
against the real endpoint, with an `eventId` starting `test-` and origin
`admin:webhook-test` — use it for the first end-to-end check, and the
manual POST only when you want to exercise the receiver without mcpmem.

Any other tool is the same check: recompute HMAC-SHA256 with your signing
key over `<X-Memory-Timestamp>.<raw body>`, compare the lowercase hex with
`X-Memory-Signature` using a timing-safe comparison, and reject a missing
header, a mismatch, or a timestamp older than a few minutes. A POST that
fails any of those is not from mcpmem.

## Quick start

The first start with a **new** database binds it to one workspace and needs an owner identity:
pass `--legacy-owner-id machine:local` for a local stdio deployment (see
[Workspaces](#workspaces-isolated-knowledge-graphs)). Later starts read the saved mapping and
need no flag.

```sh
# Knowledge-graph memory (read + write)
mcpmem --transport stdio --legacy-owner-id machine:local \
  --enable-graph-read --enable-graph-write

# Memory + semantic vector search
mcpmem --transport stdio --legacy-owner-id machine:local \
  --enable-graph-read --enable-graph-write --enable-vectors --embedding-dims 384

# Everything on — memory + vectors + code intelligence
mcpmem --transport stdio --legacy-owner-id machine:local --enable-all
```

### Use it from Claude Desktop / Claude Code

```json
{
  "mcpServers": {
    "memory": {
      "command": "mcpmem",
      "args": ["--legacy-owner-id", "machine:local", "--enable-all"]
    }
  }
}
```

That's it — your agent now has persistent memory and can index code. Trim `--enable-all` to just
the categories you want (see below).

## Entity attachments

Attach UTF-8 text files and PDFs to live entities in a workspace graph.
An attachment belongs to its parent entity in that workspace's SQLite file.
Each entity can use a filename once; a second upload with the same filename
conflicts without replacing the first attachment. Another entity can use the
same filename. Supported text files become one normalized page (UTF-8 BOM
removed, CRLF normalized). PDFs become numbered pages after rendering and
vision OCR. Code-like text files use ordinary text extraction, not the code
indexer.

Enable the `attachments` tool category (`--enable-attachments` or
`--enable-all`) and give the caller the separate `attachments` OAuth/tool scope.
`graph-write` does **not** imply `attachments`. Every operation also checks
the selected workspace: a reader can list, read pages, and download; a writer
or owner can also upload and delete. Authentication, the enabled category,
scope, and workspace grant are independent gates. `workspaceId` selects the
graph per request; omission uses a saved default only if it selects that graph.
The `/ui` entity inspector requests attachment consent separately from graph
viewing. It has a file picker, status badges, page reader, download, and
delete; the admin page has no attachment panel. `merge_entities` refuses to
merge a source that owns attachments or unfinished upload sessions; move or
delete those first.

The UI Files tab uses the same selected workspace and attachment consent. The
example below uses generated names and synthetic text.

![The UI Files tab shows one ready text attachment.](docs/images/readme-files.png)


### Upload and read limits

Allowed MIME types are `text/*`, `text/markdown`, and `application/pdf`; a
different type is refused with a named rule. HTTP
`POST /ui/api/attachments?workspaceId=<uuid>&entityName=<name>&filename=<name>`
takes the **raw file body** with its MIME type in `Content-Type`. It streams
up to **50 MiB (52,428,800 bytes)** and returns
`{"attachmentId":123,"status":"uploaded"}`; byte 52,428,801 fails with HTTP
413. Disconnects and failed uploads commit no attachment. An empty body
uploads a zero-byte file. At most four uploads stream concurrently; a full
spool answers HTTP 503 and the client should retry later. An upload idle
for 10 seconds ends with HTTP 408 and releases its slot. This route does
not raise the **16 MiB JSON-RPC `/mcp` request cap**. Do not send a 50 MiB
base64 value in one MCP call.

For MCP, call `begin_attachment_upload` with `workspaceId`, `entityName`,
`filename`, `mime`, `expectedBytes`, and a lowercase 64-character hex
`sha256`. It returns `uploadId` and `nextIndex: 0`. Send consecutive,
base64-encoded chunks with `append_attachment_chunk` (`uploadId`, `index`,
`content`); each call carries at most **1 MiB (1,048,576 decoded bytes)**.
A 50 MiB file takes **50 chunk calls**. `finish_attachment_upload` checks
the count and digest, then returns `attachmentId` and `status: "uploaded"`.
`cancel_attachment_upload` removes an unfinished session. Sessions are
bound to the principal and graph; a changed workspace default does not move
one. An unfinished session expires after one hour; it then stops counting
against the budget, and its owner can cancel it. Empty chunks are refused;
a zero-byte file begins and finishes with no chunks. A completed finish can
be repeated. Each workspace has a **256 MiB**
budget for stored bytes plus incomplete upload reservations.

Use `list_attachments` for an entity and `get_attachment` for metadata.
`read_attachment_chunk` returns up to 1 MiB of base64 content at a raw-byte
`offset`. `get_attachment_page` returns text at a Unicode-character `offset`
with `maxChars` up to 4,096. `delete_attachment` removes the attachment and
its text and vectors. The inspector uses `GET /ui/api/attachments`,
`GET /ui/api/attachments/{id}`, `GET /ui/api/attachments/{id}/pages`,
`GET /ui/api/attachments/{id}/download`, and `DELETE /ui/api/attachments/{id}`
with `workspaceId` on each request.

### Extraction, OCR, and search

Upload completion commits a pending job, not extracted text. `uploaded`
means queued; `extracting` means a worker has started. A transient failure
keeps `extracting` and exposes `errorStage` and `lastError` while the worker
retries. `ready` means page text is stored; `error` means extraction stopped.
Error stages are `config` (OCR settings), `render` (PDF renderer), `provider`
(vision service), `decode` (file or response), and `storage`. A terminal
failure leaves the original file downloadable but publishes no partial pages
or vectors. The inspector polls `uploaded` and `extracting` and stops at
`ready` or `error`.

Run `mcpmem --role mcp,indexer,extractor --enable-attachments --enable-vectors`
with the needed workspace and provider settings, or run `--role extractor`
in a separate process against the same workspace graph as the MCP process.
An MCP process without the local extractor role accepts uploads and warns
at startup: **another extractor must run**. The warning is not evidence
that one exists. The extractor stores page text; the `indexer` role embeds
its segments. Profile rebuilds read that stored text and do not repeat OCR.
Ready attachments appear in semantic, hybrid, vector, and MMR search when
the caller has `vectors` **and** `attachments` scopes. Hits include
`filename`, `page`, `excerpt`, `attachmentId`, and `entityName`, even without
`includeChunks`. The optional
`includeAttachments: false` excludes attachments before ranking and `topK`;
without attachment consent, entity and relation search still works.

A local extractor wakes immediately after an upload commit, so `ready`
follows the upload without a fixed poll interval. A separate extractor
process has no local wake: it checks the durable queue for new work every
30 seconds. An idle extractor emits no repeating completion log.

PDF hosts need Poppler **outside** the Rust binary and crates.io package.
Install `poppler-utils` on Debian/Ubuntu or `poppler` with Homebrew, and
put both `pdfinfo` and `pdftoppm` on the extractor process's `PATH`.
Check the commands before deployment (identical in Bash and fish):

```sh
command -v pdfinfo && command -v pdftoppm && pdfinfo -v && pdftoppm -v
```

The render step refuses a PDF with more than 64 pages or a page over
16,777,216 pixels, kills a renderer that stalls past 8 seconds, and refuses
a rendered page over 32 MiB. A refusal is a transient `render` failure that
the worker retries.

Configure a separate full vision endpoint, never the `[indexer] openai-url`
embedding endpoint:

```toml
[ocr]
model = "gpt-4o-mini"
provider = "inherit"
# vision-url = "https://api.openai.com/v1/chat/completions"
# api-key-file = "/path/to/vision-key"
```

`inherit` uses the primary OpenAI or OpenAI-compatible embedding provider
and its effective key. Only a first-party `openai` provider can default to
`https://api.openai.com/v1/chat/completions`. An inherited
`openai-compatible` provider needs an explicit `vision-url` outside the
default OpenAI host; its key must never go to that host. An explicit
`openai` OCR provider needs a readable `api-key-file` with a non-empty key.
Missing or invalid OCR settings fail PDF jobs at `config` before any provider
request. Text extraction does not need OCR settings or Poppler. Missing or
failing `pdfinfo` or `pdftoppm` fails a PDF job at `render`, never with
apparently successful OCR.

## Tools are opt-in by category

**Nothing is exposed until you enable its category.** Disabled tools are hidden from `tools/list`
and rejected from `tools/call` as if they never existed — least privilege by default.

| Flag | Category | Tools |
|------|----------|-------|
| `--enable-graph-read` | **graph-read** | `read_graph`, `search_nodes`, `open_nodes`, `get_entity`, `graph_stats`, `search_relations`, `find_path`/`find_all_paths`, `get_neighbors`, `describe_entity`, `list_entity_types`, `list_relation_types`, `suggest_taxonomy`, `export_graph`, `extract_subgraph`, `batch_get_entities`, `entity_exists`, `degree` |
| `--enable-graph-write` | **graph-write** | `create_entities`, `create_relations`, `add_observations`, `delete_entities`, `delete_observations`, `delete_relations`, `upsert_entities`, `merge_entities`, `rename_entity`, `set_type_description`, `compact` |
| `--enable-attachments` | **attachments** | `begin_attachment_upload`, `append_attachment_chunk`, `finish_attachment_upload`, `cancel_attachment_upload`, `list_attachments`, `get_attachment`, `read_attachment_chunk`, `get_attachment_page`, `delete_attachment` |
| `--enable-vectors` | **vectors** | `vector_*` + `hybrid_search` |
| `--enable-code` | **code** | `code_index`, `code_outline`, `code_search`, `code_get_symbol`, `code_watch`, `code_embed`, `code_semantic_search` |
| `--enable-all` | *(all)* | Every category. Overrides the individual flags. |

On a server that carries credentials the list is filtered a second time, **per
caller**: the static bearer token holds `--static-bearer-scopes` (every enabled
category by default), and an issued OAuth token holds exactly the scopes the
human approved. A category the server enables can still be invisible to one
caller — see [Authentication](#authentication) and
[`docs/runbooks/oauth-deployment.md`](docs/runbooks/oauth-deployment.md).

The database path is resolved in order:

1. `--memory-file` / `-f` flag
2. `MEMORY_FILE_PATH` environment variable
3. Default: `memory.mcpmem` in the working directory

The same SQLite file works with or without `--enable-vectors`, so you can populate the graph
plain and later serve it with vectors enabled.

### Soft taxonomy validation

A write that names an entity type or relation type the server does not know
yet always succeeds. The server never refuses an unknown type; instead the
write response gains a `taxonomySuggestions` object on every result whose
authored type is new. Suggestions are advisory only — nothing enforces them.

```json
"taxonomySuggestions": {
  "similarTypes": [ { "name": "person", "score": 0.9 } ],
  "exampleEntities": [ { "name": "alice", "entityType": "person" } ],
  "exampleRelations": [ { "from": "alice", "relationType": "works_at", "to": "acme" } ]
}
```

- `similarTypes` always lists `{ "name", "score" }` pairs from the offline
  string engine. With the semantic tier enabled the list is sorted
  semantically first, then filled by the offline engine.
- `exampleEntities` (objects with `name` and `entityType`) and
  `exampleRelations` (objects with `from`, `relationType` and `to`) are
  present on the semantic tier only; without it the object holds just
  `similarTypes`.

The offline tier always runs: it compares the authored name against existing
type names in the same graph. The semantic tier is additive: it needs
`--enable-vectors`, a build with the `indexer` Cargo feature, and a serving
`[indexer]` profile (see [Configuring the embedding worker](#configuring-the-embedding-worker)).
With those in place, the indexer worker also embeds taxonomy subjects (type
names and relation triples) and the suggestion engine matches against the
serving snapshot.

`suggest_taxonomy` exposes the same engine as a standalone tool (category
`graph-read`). It takes a `query` value, an optional `kind`
(`entityType`, `relationType`, `entity` or `relation`; default
`entityType`), and an optional `topK` (1..100; default 10). The response
shape matches `taxonomySuggestions` above.

### Type descriptions

An entity type or relation type can carry an optional description that says
what the type means and what members are expected. `set_type_description`
(category `graph-write`) writes it: `kind` is `entityType` (default) or
`relationType`, `name` is the exact type name, and `description` is the text
(an empty string clears it). The type row is created when no member exists
yet, so a description can register a type before its first use.
`list_entity_types` and `list_relation_types` return the `desc` field on
every described type, alongside `type` and `count`.

### Observation format (1.0)

MCP observation writes use objects: `{ "body": "…", "occurredAtUs": 1780000000000000 }`.
`occurredAtUs` is optional; the server always returns `createdAtUs` and
`originEntityName` (both explicitly `null` when unknown). Search and embeddings index only
`body`.

`--legacy-observations` is a deprecated 1.x MCP-only compatibility adapter for clients that
still send and receive string arrays. It is disabled by default, needs the `mcp` runtime
role, and will be removed in 2.0.0. It does not change stored data or the web UI.

### Transports

| Transport | Flag | Description |
|-----------|------|-------------|
| stdio | `--transport stdio` | Newline-delimited JSON-RPC over stdin/stdout (default; for Claude Desktop / Claude Code) |
| http | `--transport http --bind 0.0.0.0:8080` | MCP Streamable HTTP (POST/GET `/mcp`, SSE) |

The stdio transport dispatches up to `--stdio-concurrency` requests in parallel (default 8).
The server can process pipelined requests at the same time. Responses are correlated by JSON-RPC id
and may arrive in completion order. Set `--stdio-concurrency 1` for strict request/response
ordering (e.g. when pipelining order-dependent writes without awaiting each response).

### Authentication

The `http` transport accepts an optional bearer token (stdio is never authenticated). Set it with
`--auth-token`, `--auth-token-file` (trimmed; an empty file is rejected), or the
`MCP_MEMORY_AUTH_TOKEN` environment variable.

```sh
mcpmem --enable-all --transport http --bind 0.0.0.0:8080 --auth-token "s3cr3t"
```

On HTTP the token is sent as `Authorization: Bearer <token>`; comparison is constant-time.
An `http` transport **refuses to start without OAuth or a bearer credential** — this token,
or `--oidc-issuer` below. Binding an open, unauthenticated graph is no longer possible; see
[Workspaces](#workspaces-isolated-knowledge-graphs).

By default the token grants every enabled tool category. Narrow it with
`--static-bearer-scopes`, a comma-separated list of category slugs
(`graph-read`, `graph-write`, `vectors`, `attachments`, `code`); a call to a tool outside the
list is refused. The list also gates the built-in graph viewer, with or without
a token: omit `graph-read` and the data routes — `/ui/api/graph`,
`/ui/api/search`, `/ui/api/node`, `/ui/api/expand`, `/ui/api/relation` and
`/ui/api/workspaces` — answer 403, so the viewer loads and stays empty.

```sh
mcpmem --enable-all --transport http --auth-token "s3cr3t" \
  --static-bearer-scopes graph-read,vectors
```

### OAuth 2.1 (remote connectors)

`--oidc-issuer` makes `mcpmem` its own **OAuth 2.1 authorization server**. A
remote MCP connector can discover it, register itself, send its human to your
OpenID Connect provider, request enabled tool-category scopes, and call tools
under an issued token. `mcpmem` mints opaque tokens and stores only their
digests. The provider authenticates the human and nothing more.

The connector scopes are `graph-read`, `graph-write`, `vectors`,
`attachments`, and `code`. A principal entry is the ceiling for each connector
consent grant. The separate `admin` scope is for the reserved administration UI
client. Machine credentials can never hold `admin`.


A build without the `oauth` feature **refuses `--oidc-issuer` at startup**: it
serves no authorization, consent or token endpoint, and half an authorization
server is worse than none. The feature is on by default.

For one worked setup from nothing, see
[Setting it up with Google](#setting-it-up-with-google) below.

The shortest configuration that works:

```sh
mcpmem --enable-all --transport http --bind 0.0.0.0:8443 \
  --public-url https://mem.example.com \
  --oidc-issuer https://accounts.example.com \
  --oidc-client-id mcpmem-prod \
  --principals-file ./principals.json \
  --tls-cert ./cert.pem --tls-key ./key.pem
```

On a fresh data directory, the first start also needs `--legacy-owner-id`
naming a registered identity — `machine:local` for a local operator — because
the migration binds the memory file to one workspace owner (see
[Workspaces](#workspaces-isolated-knowledge-graphs)). Later starts need no flag.

Register the redirect URI `https://mem.example.com/oauth/callback` at the
provider, and list the humans who may authorize — identity is `iss` plus `sub`,
and their `scopes` is the ceiling a connector may be granted:

```json
[{ "name": "adam", "iss": "https://accounts.example.com",
   "sub": "109876543210987654321", "scopes": ["graph-read", "graph-write"] }]
```

Behind a proxy that ends TLS, pass `--oauth-trust-forwarded-proto` instead of
`--tls-cert`/`--tls-key`. That flag also decides which address the per-peer
request limits count, so the proxy must **set** `X-Forwarded-For` rather than
append to a client-supplied one, **and the process must be bound where only the
proxy can reach it** (`--bind 127.0.0.1:8080`). Anyone who can open a socket to
it directly chooses their own bucket, and every limit is then bypassable.

**The static bearer token above still works, unchanged.** A server may run both:
a request carrying an issued OAuth token is resolved as that token, and anything
else falls back to the static token.

The graph viewer takes **either** credential in the `Authorization` header. On
an OAuth server, opening `/ui` runs the same login as the admin UI: the viewer
is a reserved PKCE client of this server's own AS, so the first 401 redirects
it through the consent flow and it keeps the resulting access token in
`sessionStorage` — no token to paste. The reserved browser clients are seeded
only when the UI is compiled and enabled; a build without the `ui` feature or
a server started with `[server] ui = false` answers 404 on every `/ui*` path,
and there is no browser login to run. On a no-OAuth server, the static token
routes below apply: open
`https://mem.example.com/ui#token=<access token>`, and the viewer keeps the
token client-side and sends it as a header. The fragment never reaches the
server, so the token stays out of the proxy log. The `?token=` query fallback on
the data endpoints takes the static token alone — an OAuth token in a URL is
refused.

#### Setting it up with Google

Six steps, from nothing to a working connector. `https://mem.example.com` stands
for your own `--public-url` throughout.

**1. Create the OAuth client at Google.** In the Google Cloud console, open
**APIs and Services → Credentials → Create credentials → OAuth client ID**, and
choose the application type **Web application**. *Starting point, not checked
against the console:* Google moved this area into the Google Auth Platform. The
labels may differ from the ones above. The result is the same pair of values:
one client ID that ends `.apps.googleusercontent.com`, and one client secret.

A Google web application client is confidential. Google's own documentation
states that a web server application needs a secret, and that PKCE does not
stand in for one. So `--oidc-client-secret-file` is not optional here, although
`mcpmem` leaves it optional for a public client elsewhere. The file is trimmed,
so a trailing newline is harmless.

```sh
# Identical in Bash and fish.
printf '%s' 'GOCSPX-your-secret' > ./google-client-secret
chmod 600 ./google-client-secret
```

**2. Register the exact redirect URI.** Add one authorized redirect URI to the
same client:

```
https://mem.example.com/oauth/callback
```

That is `{public_url}/oauth/callback`, byte for byte. Google needs `https` and
compares the value exactly. A trailing slash is a different URI, and the login
then fails with `redirect_uri_mismatch`.

**3. Find a subject identifier.** Google's issuer is
`https://accounts.google.com`. `mcpmem` reads the authorization endpoint, the
token endpoint and the key set from its discovery document on the first login.
Check that document first:

```sh
# Identical in Bash and fish.
curl -fsS https://accounts.google.com/.well-known/openid-configuration \
  | jq '{issuer, code_challenge_methods_supported, scopes_supported}'
```

It prints `https://accounts.google.com`, a list that holds `S256`, and a scope
list that holds `openid` and `email`. `S256` is the only challenge method this
server offers, and `openid email` is the scope pair it asks Google for.

Identity is `iss` plus `sub`, never the email address: Google lets a human
change the address, so `mcpmem` keeps it as display text only. Google's `sub` is
a numeric string.

The way that always works is one refused login. Put a placeholder entry in the
principals file, start the server with the command line of step 5, and add the
connector as step 6 describes. Sign in at Google once. `mcpmem` writes its log
to standard error, so read that:

```
2026-09-11T09:12:44.512744Z  WARN mcpmem::oauth_routes: an upstream login was refused reason=no principal is registered for https://accounts.google.com 109876543210987654321
```

The number in that line is the `sub`. *Starting point, not checked against the
console:* a Google Workspace administrator can also read a numeric unique ID for
each user in the admin console, and that ID is reported to be the same value.
This document does not confirm it.

**4. Write the principals file.** One entry per human. `scopes` is the ceiling:
the consent page offers the intersection of what the connector asked for and
what the entry holds.

```json
[
  {
    "name": "adam",
    "iss": "https://accounts.google.com",
    "sub": "109876543210987654321",
    "label": "Adam Bankowski",
    "scopes": ["graph-read", "graph-write"]
  }
]
```

`iss` must equal `https://accounts.google.com`. `mcpmem` trims each field and
then compares the pair as plain strings. An empty file, an unknown scope, or a
duplicate `iss` and `sub` pair stops the server at startup.

**5. The command line.**

```sh
# Identical in Bash and fish.
mcpmem --enable-graph-read --enable-graph-write \
  --transport http --bind 0.0.0.0:8443 \
  --public-url https://mem.example.com \
  --oidc-issuer https://accounts.google.com \
  --oidc-client-id 1234567890-abc123.apps.googleusercontent.com \
  --oidc-client-secret-file ./google-client-secret \
  --principals-file ./principals.json \
  --tls-cert ./cert.pem --tls-key ./key.pem
```

On the very first start, add `--legacy-owner-id machine:local` (or the stable
ID of a human in `principals.json`): the workspace migration binds the memory
file to one owner (see [Workspaces](#workspaces-isolated-knowledge-graphs)).

`--oidc-issuer` needs `--transport http`, `--public-url`, `--oidc-client-id`,
`--principals-file`, and TLS. It also needs the `mcp` runtime role, which is the
default. Each missing one is its own startup refusal. An OAuth flag without
`--oidc-issuer` is refused too, rather than ignored. Only the categories you
enable are advertised, so the `--enable-*` flags decide which scopes exist at
all.

**6. Add the connector in Claude.** Settings → Connectors → **Add custom
connector**, with the URL `https://mem.example.com/mcp`. Claude reads the two
discovery documents, registers itself at `POST /oauth/register`, and opens the
Google login. After Google answers, `mcpmem` serves its own consent page, which
names the client, the human, and one checkbox per offered scope, with a
**Select all** box that ticks every scope at once. Approving sends
Claude back to `https://claude.ai/api/mcp/auth_callback` with a code, which it
exchanges for a token.

`claude.ai` and `chatgpt.com` are the default hosts allowed to serve a client
identifier metadata document, so neither needs a `--cimd-allowed-domain` flag.

#### The admin UI

An operator can manage principals in a browser at
[`https://mem.example.com/ui/admin`](https://mem.example.com/ui/admin). The page
is its own OAuth client: it runs a PKCE login against this server's
authorization server — the reserved `mcpmem-admin-ui` client, registered at
startup — and asks for the **`admin` scope**, so it needs no connector and no
active MCP session. **The first admin is a built-in**: put `admin` in the
`scopes` of one principals-file entry, and that human is the way in. Every
principal an admin then adds, edits or removes lives in SQLite, never in the
JSON file.

**How a sign-in looks.** Opening `/ui/admin` with no saved token asks this
server's authorization server to log you in, and that redirects you to the
upstream provider named by `[oauth]` — the same Google (or other IdP) login
the connector flow above uses. After the provider signs you in, `mcpmem`
serves its own consent page naming the client (`mcpmem admin UI`), the human,
and the `admin` scope; approving it stores the access token in the browser's
`sessionStorage` and renders the page. The sign-in drops to a refusal before
that when your principals-file entry holds no `admin` (the consent page
reports you hold none of the requested scopes), and outright when you are not
on the principals list at all — which is where the approval waitlist below can
record you as pending instead.

The page lists all principals together — built-ins and runtime rows — and
offers edit, add and remove for the runtime ones. The scopes list in the
principal form has **Select all** and **Clear** buttons that tick or empty
every scope at once. Removing a runtime principal revokes its live token
families immediately — an already-minted access token is refused from the
moment of deletion, not after its one-hour TTL — and every refresh and new
login is refused from that moment.

The graph viewer signs in the same way: `/ui` is a reserved PKCE client too
(`mcpmem-graph-ui`, asking for the `graph-read` scope alone), so an OAuth
server serves both pages with one login. Both shells carry the same topbar,
linking Graph and Administration each way.

**Built-ins are immutable, server-side.** An entry from the principals file
cannot be edited, removed, or shadowed: a runtime row whose `iss` and `sub`
collide with a built-in key is refused with `409`. A stale runtime row under a
built-in key stays listed, marked **masked by built-in**, with its edit and
remove controls hidden — the JSON entry wins the collision, so the masked row
can never affect logins.

**The approval waitlist.** With `approval-waitlist` on, a refused login is
recorded instead of only refused, and the admin page can promote the entry
(**Approve**) or discard it (**Dismiss**). Approving creates a runtime
principal in the same step, starting with the scopes the admin picks; the
`default-new-principal-scopes` list arrives pre-checked. The list stays
bounded: an entry expires 24 hours after its first attempt — a retry refreshes
the name and last-seen time but not the clock — and it holds at most 25
entries, evicting the least-recently-seen first.

Keep the **Sign-in pending** tab open. When an administrator approves the
account, **Continue** opens the original app’s consent screen. With JavaScript
disabled, use **Check approval**. The tab can resume the original sign-in for
up to ten minutes from its start. After expiry or a server restart, start a
new connection from the app. A new sign-in also works if a busy server has
reached its limit of 256 waiting tabs and expired the oldest one.

The three keys, all under `[oauth]`:

| Key | Default | Meaning |
|---|---|---|
| `approval-waitlist` | `false` | Record a refused login for later approval instead of refusing outright |
| `approval-waitlist-ttl-seconds` | `86400` | How long an entry lives, from first attempt. `0` disables the TTL sweep; the 25-entry cap always applies |
| `default-new-principal-scopes` | `["graph-read"]` | Scopes a promoted entry starts with; the Approve dialog offers these pre-checked |

**Revocation matches by display name.** The token rows store the principal's
`name`, so removing a principal revokes every family under that name. The v1
limitation: a principal renamed, then deleted, leaves the families under the
old name alive until they expire — an access token lives at most one hour, a
rotating refresh family at most 30 days. Renaming or rescoping a principal
changes only future grants; a granted scope is the grant's own value, by
design.

Deployment, connector setup, revocation, and what each refusal means:
[`docs/runbooks/oauth-deployment.md`](docs/runbooks/oauth-deployment.md).

### TLS (HTTPS)

The `http` transport can be served over TLS (rustls, `ring` provider). Provide a PEM certificate
chain and private key via `--tls-cert` / `--tls-key` (both must be set together, or startup
refuses); the `MCP_TLS_CERT` / `MCP_TLS_KEY` environment variables are accepted as fallbacks.
TLS encrypts the channel but is not a credential, so without OAuth the server still needs a
bearer token to start (see [Workspaces](#workspaces-isolated-knowledge-graphs)).

```sh
mcpmem --enable-all --transport http --bind 0.0.0.0:8080 --auth-token "s3cr3t" \
  --tls-cert ./cert.pem --tls-key ./key.pem
```

### Web UI

The hosted landing page is
[`https://mcpmem.abankowski.pl`](https://mcpmem.abankowski.pl). Its hosted UI
is [`https://mcpmem.abankowski.pl/ui`](https://mcpmem.abankowski.pl/ui). You
must sign in to use the hosted UI. It is not an anonymous graph demo.

The `http` transport also serves a **React knowledge-graph UI**. Open
[`http://<bind>/ui`](http://127.0.0.1:8080/ui) in a browser to explore a graph:

- The **graph page** at `/ui`: a force-directed `<canvas>` layout with pan and
  zoom, coloured rings, drag-pin and connect mode, a live legend, double-click
  neighbourhood expansion, a node inspector, and a workspace dropdown.
- The **search page** at `/ui/search`: full-text (FTS5, prefix /
  search-as-you-type) and vector-mode search with entity-type and relation-scope
  filters.
- The **administration page** at `/ui/admin`: principals, the approval
  waitlist, workspaces and grants, webhook subscriptions, managed repositories,
  and vector-store statistics. It is its own OAuth client with the `admin`
  scope. The `/ui/admin/callback` path serves the same shell.

The images below use an isolated local graph with generated names and
synthetic text.

![The graph page shows four synthetic note entities.](docs/images/readme-graph.png)

![The search page returns a synthetic direct-search result.](docs/images/readme-search.png)

The UI is a **built React bundle** (Vite), embedded into the binary at compile
time from `ui/dist` and served from `/ui/assets/*`. It has no telemetry and no
external runtime dependencies except the Google Fonts stylesheet that the shell
loads for its designed type faces. The token font stacks fall back to system
faces when the fonts are unreachable, so an airgapped host still renders with
the correct layout. It is a distinct browser front-end. It uses only the
`/ui/*` HTTP routes below and adds no MCP tools or stdio behavior.

| Route | Purpose |
|-------|---------|
| `GET /ui`, `GET /ui/search`, `GET /ui/admin`, `GET /ui/admin/callback` | The app shell pages (the built React app; the shell carries no graph data, so it needs no auth). |
| `GET /ui/assets/{name}` | One built asset (JavaScript or CSS), with the manifest's content type and byte count and immutable cache headers (the hashed names never change). |
| `GET /ui/api/graph` | A page of the graph: `{ entities, relations, entityTypes, stats, page }`. Entities carry `obsCount` (not the observation bodies — those are lazy-loaded). Query params: `workspaceId` (selected workspace), `entityType` (filter), `offset`, `limit` (≤ 1,000), `token`. |
| `GET /ui/api/search` | The `{ results, count, elapsedMs }` envelope of SearchHit rows: entity, relation, or attachment kinds. Query params: `workspaceId`, `q` (must be given), `mode` (`direct` default, `semantic`, `hybrid`), `scope` (`nodes` default, `relations`), `type` (the entity type in nodes scope, the relation type in relations scope), `from`/`to`/`relationType` (relation filters), `k` (`10`/`20`/`50`; results may be fewer), `token`. |
| `GET /ui/api/node` | One entity with its observation **bodies**, lazy-loaded by the inspector on select. Query params: `workspaceId`, `name` (must be given), `token`. |
| `GET /ui/api/expand` | One node's neighbourhood `{ entities, relations }` for double-click traversal. Query params: `workspaceId`, `name` (must be given), `depth` (1–3), `direction` (`outgoing`/`incoming`/`both`), `token`. |
| `GET /ui/api/relation` | One exact relation triple (`from`, `to`, `relationType`) with its observations and attributes; 404 when the triple is absent. |
| `GET /ui/api/types` | The entity and relation type catalogues with their descriptions. |
| `GET /ui/api/workspaces` | The caller's accessible workspaces for the dropdown: `{ workspaces, nextCursor }`, the same page shape as the MCP `list_workspaces` tool. Query params: `cursor`, `limit` (≤ 100), `token`. Private graphs of other callers never appear. |
| `GET /ui/api/session` | The caller's scopes, principal name, workspace role and the compiled feature set — what the shell shows as its authentication state. |
| `POST /ui/api/mutations` | The one write route: `{ workspaceId, operation, payload }` for every graph write the UI offers. |
| `GET`/`POST` /ui/api/attachments, `GET`/`DELETE` /ui/api/attachments/{id}, `GET /ui/api/attachments/{id}/pages`, `GET /ui/api/attachments/{id}/download` | The attachment routes behind the `attachments` category (see [Entity attachments](#entity-attachments)). |
| `/ui/api/principals`, `/ui/api/waitlist/*`, `/ui/api/workspaces/*` (admin), `/ui/api/vectors/stats`, `/ui/api/webhooks/*`, `/ui/api/repos/*` | The administration adapters, gated by the `admin` scope and their Cargo features. |

Each graph or list response carries a `page` cursor: `{ offset, limit, returned, hasMore }`.
The cursor controls Prev and Next without a second request. Search returns a result set, not a cursor: its `count` is the number of rows in this response and `k` bounds it. The list endpoints omit
observation bodies (they ship only `obsCount`) to keep payloads small; the inspector fetches
the bodies for the one selected node via `/ui/api/node`. Responses are gzip/brotli-compressed
when the client advertises it, and the canvas uses a **Barnes-Hut** (O(_n_ log _n_)) force
layout with viewport culling so large pages and hub expansions stay at interactive frame
rates.

The viewer reads the graph, so `/ui/api/graph`, `/ui/api/search`, `/ui/api/node`,
`/ui/api/expand`, `/ui/api/relation` and `/ui/api/workspaces` need
**`--enable-graph-read`** (or `--enable-all`); without it they return `403` and the page says
so. They honor the same credential
as the MCP endpoints: with OAuth on, the viewer fetches its own access token
through the login flow when the server's 401 challenge names the authorization
server; otherwise pass a token as `Authorization: Bearer <token>`, as a
`?token=` query parameter, or open `http://<bind>/ui#token=<token>` — the
`#`-fragment stays client-side (never sent to the server or written to logs)
and the page forwards it as a header.

```sh
mcpmem --enable-graph-read --transport http --bind 127.0.0.1:8080 \
  --auth-token "s3cr3t" --legacy-owner-id machine:local
# then open http://127.0.0.1:8080/ui#token=s3cr3t in a browser
```

#### Opting out of the UI

Two switches, one at build time and one at runtime:

- **The `ui` Cargo feature** (on by default) compiles the module. A build without it serves a
  smaller binary, and it **refuses an explicit `--ui true` at startup** with
  `the ui build feature is not compiled into this binary`.
- **`[server] ui = false`** turns the compiled module off at runtime: every `/ui*` path answers
  a plain 404 (the module never attaches), and the two reserved browser OAuth clients are not
  seeded, so no browser session exists to sign into. `--ui` takes a value, so the command line
  beats the file — `--ui true` turns the UI back on for one process.

#### Serving the UI behind a path prefix

The built pages load their assets and their API calls relative to the current page, so a
**prefix-stripping reverse proxy** can serve the app under any path — for example `/mem`:

```nginx
location /mem/ { proxy_pass http://127.0.0.1:8080/; }
```

The app boots at every page under the prefix, requests no root asset and no origin-level OAuth
URL, and never bypasses the proxy. The OAuth discovery documents still live at the origin
(RFC 8414 / RFC 9728); the OAuth deployment runbook names every location a stripping proxy
must forward.

## Workspaces (isolated knowledge graphs)

A **workspace** is one complete knowledge graph — entities, relations, observations, indexes,
events, and webhook subscriptions — in its own SQLite file. Workspaces give MCP ownership and
access control to the graph: each workspace has an owner, a visibility, optional grants, and a
per-identity default selection.

The feature is on by default; every server opens the workspace registry at startup, and every
graph, vector, and webhook tool resolves one workspace per call. The file you pass with
`--memory-file` becomes the legacy workspace, so existing data stays in place. The registry
lives at `<memory-file>.workspaces.sqlite`, new graph files under
`<memory-file>.workspaces/<workspace-id>.sqlite`, and code-project databases do **not** become
workspaces. Design and rollout decisions:
[`docs/superpowers/specs/2026-10-01-workspaces-design.md`](docs/superpowers/specs/2026-10-01-workspaces-design.md).

### Creating and listing workspaces

`create_workspace` takes a `name` and a `visibility` — `"private"` or `"public"` — and makes the
caller the owner:

```sh
create_workspace {"name": "Research", "visibility": "private"}
```

The result is a `WorkspaceView`: `workspaceId, name, visibility, role, isDefault`. The first
workspace a caller creates becomes that caller's saved default; a later one never replaces it.
`list_workspaces` pages through every workspace the caller can access — owned, granted, and
public — sorted by immutable workspace ID, with an opaque `cursor` and `limit` (default and
maximum 100); `nextCursor` is `null` after the last page. `get_workspace` reads one; only the
owner sees the `ownerId`.

### Renaming a workspace in the web UI

The owner can use **Rename** in the admin Workspaces page with the
`graph-write` scope. The page sends `PATCH /ui/api/workspaces/{id}` with
`{"name":"Research archive"}`. A name already used by another workspace
the same owner owns returns HTTP 409. The workspace ID, grants, visibility,
graph data, and saved defaults do not change.

### Ownership and stable identities

Each workspace has one owner, identified by a **stable ID**, never a display name:

| Identity | Form |
|---|---|
| human (OIDC) | `human:` + base64url of `issuer` NUL `subject`, from the verified issuer and subject |
| local stdio | `machine:local` |
| static bearer token | `machine:static` |
| machine accounts created over MCP | `machine:<uuid>` |

`create_machine_account` issues a machine credential with tool-category scopes
(`graph-read`, `graph-write`, `vectors`, `attachments`, `code`) and shows the
random bearer token **exactly once**; the registry stores only its digest.
`list_machine_accounts` and `revoke_machine_account` manage the accounts.
Revocation stops the credential on its next request. Machine credentials
can never hold `admin`; only an `admin` human or trusted local
stdio may manage machine accounts. A principal that owns a workspace cannot be removed: the
admin UI and MCP refuse the deletion.

### Access, roles, and public reads

| Caller | Private read | Private write | Change grants/visibility | Public read |
|---|---|---|---|---|
| Owner | Yes | Yes | Yes | Yes |
| Writer (granted) | Yes | Yes | No | Yes |
| Reader (granted) | Yes | No | No | Yes |
| Any other authenticated identity | No | No | No | Yes |
| Anonymous HTTP | No | No | No | No |

`grant_workspace_access` grants `reader` or `writer` access to a registered identity;
`revoke_workspace_access` removes the grant; `list_workspace_grants` lists them. Only the
**owner** grants, revokes, changes visibility (`set_workspace_visibility`), and manages webhook
subscriptions. A public graph is readable by **any authenticated identity** and
grants no writes. Public does not mean anonymous. An unrelated caller reading a
public graph gets role `"public"`. A known public workspace with no write grant
returns an access error on writes.

An unknown workspace ID and an inaccessible *private* workspace ID return the **same not-found
result** — the response leaks neither the name nor the owner.

### Defaults and explicit overrides

Every graph, vector, and webhook tool accepts an optional `workspaceId`. Omission uses the
caller's saved default; **an explicit ID never changes that default**. `set_default_workspace`
saves the default for the calling identity. When a grant or machine account is revoked, or a
public graph becomes private, affected defaults are cleared in the same transaction; nothing
selects another workspace automatically. A call without `workspaceId` and without a valid
default fails with `workspace selection required` — it never silently picks a public graph. A
newly authenticated identity must select one explicitly or set a default over MCP.

### Selecting a workspace in the viewer

The `/ui` viewer's workspace dropdown lists every graph the signed-in identity can access,
starts on the saved default, and shows no graph until selection when there is none. A switch
changes only this browser session — it never calls `set_default_workspace` — and every
`/ui/api/graph`, `/ui/api/search`, `/ui/api/node`, and `/ui/api/expand` request carries the
selected
`workspaceId`.

### Admin webhook selection

Like the MCP webhook tools, the admin webhook routes need both the current admin gate and
ownership of the selected workspace. The admin page's webhook controls have their own **owner
workspace ID** field: a blank field uses the owner's saved default, an explicit ID is appended
to every webhook request, and access or selection errors are shown beside the field. The page
works with an `admin`-only token — it never depends on the `graph-read`-gated
`/ui/api/workspaces` list.

### HTTP startup needs OAuth or a bearer credential

The `http` transport now **refuses to start** without OAuth or a bearer credential, instead of
binding an open, unauthenticated listener:

```text
HTTP requires OAuth via --oidc-issuer or a bearer via --auth-token,
--auth-token-file or MCP_MEMORY_AUTH_TOKEN
```

The old open-HTTP mode, which admitted anonymous requests as a machine identity, is gone; an
anonymous HTTP caller has no identity and can read nothing. Local stdio keeps its
`machine:local` identity and needs no credential.

### First migration and rollout

The first start after this change binds the existing memory file to one legacy workspace. It
needs `[workspaces] legacy-owner-id` (or `--legacy-owner-id`) naming an existing stable human or
machine ID: that identity becomes the legacy workspace's owner and initial default. Startup
refuses an absent or unregistered value. Later starts read the saved mapping and need no key.

Migration applies marker **schema version 14** to every graph file. It revokes existing OAuth
tokens and codes and deletes login rows, so every OAuth client must sign in again; it moves no
graph data. A pre-workspace binary refuses a marked file. Stop every old server process first,
back up the graph files **and** the registry as one set, and roll back only with a
workspace-aware binary.

Existing webhook subscriptions stay active after migration. Their rows have no manager field,
so a former writer's endpoint can keep receiving events until the new owner removes the
subscription. Before the first start, count the live entities and list the active endpoints on
the actual database. Set `DB` to the path from the server config; the command is identical in
Bash and fish:

```sh
# entity count — a zero count cannot prove data preservation
sqlite3 -readonly "$DB" 'SELECT COUNT(*) AS live_entities FROM entity WHERE flags = 0;'
```

```sh
# active legacy endpoints — show this list to the new owner
sqlite3 -readonly "$DB" 'SELECT subscription_id, endpoint FROM webhook_subscription WHERE enabled = 1 ORDER BY subscription_id;'
```

## Code intelligence (`--enable-code`)

Point the server at a source tree and it parses it with **tree-sitter** into a persistent,
searchable **code map** — symbols, signatures, and a call graph — turning the memory server into a
token-cheap navigator for terminal coding agents (Claude Code, opencode, codex, …). Because
symbols are ordinary graph entities, every graph tool (`search_nodes`, `extract_subgraph`,
`get_neighbors`, `find_path`, and `hybrid_search`) works on code for free.

- **What it stores.** Functions, classes, methods, modules, and constants become entities named
  `relpath::symbol` with type `code:<kind>`. Metadata (file, line range, signature, first doc
  line, language) lives in observations. Edges: `defines` (file→symbol) and `calls`/`references`
  (caller→callee). Bodies are **not** stored by default — only signatures and line ranges, so an
  agent reads the exact lines on demand (far fewer tokens than grep-then-read-whole-file).
- **Semantic code search.** Pass `code_index {"snippets": true}` to also store each symbol's
  bounded body text; embed those with your model via `code_embed`, then `code_semantic_search`
  does ANN (usearch **HNSW**) lookup to find code *by meaning*. Embeddings live in a dedicated
  `code_vector` table in each per-project database, keyed by symbol id; dimension defaults to
  **768** (`--code-embedding-dims`).
- **Incremental & live.** Each file's content hash is stored, so re-indexing only re-parses what
  changed. `code_watch` keeps the map fresh automatically, re-indexing on save (debounced).
- **Honest edges.** A `calls` edge is created only when the callee name resolves to exactly one
  definition; ambiguous references are dropped rather than recorded as false edges. Call edges are
  most complete after indexing the whole repo root in one pass.
- **Project isolation.** Each project is a dedicated, independent database — index many repos
  without collisions.
- **11 languages.** Rust, Python, JavaScript, TypeScript/TSX, Go, Java, C, C++, Ruby, PHP, Scala. Header
  files are indexed alongside sources. The walk honors `.gitignore` and skips
  `target`/`node_modules`/`dist`/`build` and oversized files.

| Tool | Purpose |
| --- | --- |
| `code_index` | Parse a file/dir into the graph (incremental; `force` to re-parse all, `snippets` to store bodies). |
| `code_outline` | List the symbols defined in one file (kind, lines, signature). |
| `code_search` | Full-text search over symbols → compact location rows (filter by `kind`/`lang`). |
| `code_get_symbol` | A symbol's metadata plus its callers and callees. |
| `code_watch` | Index a directory and re-index changed files on save (debounced). |
| `code_embed` | Attach client-computed embeddings to indexed symbols (batch). |
| `code_semantic_search` | ANN (HNSW) search over embedded symbols by a query vector. |

```bash
mcpmem --enable-code --transport stdio
# then, over MCP:  code_index {"path": "src", "project": "my-repo"}
```

## Semantic & hybrid search (`--enable-vectors`)

The store serves one thing: a snapshot of chunk embeddings, republished by the
indexer worker. Every vector search is an exact scan of that snapshot; there is
no approximate index.

### Chunked embeddings

The indexer splits each owner into chunks: an **identity chunk** per entity
(its name and type), one chunk per **observation**, one chunk per live
**relation** (the triple `from -> TYPE -> to`), and the persisted text
segments of a ready attachment. A PDF page can have more than one segment.
Chunk rows live in the `chunk_vector` table, keyed by serving profile and
owner. Search ranks owners by their best matching chunk, so a hit identifies
the page and exact segment that matched.

- **Kind-marked rows and `filter`.** Every result row carries `kind` —
  `"entity"`, `"relation"`, or `"attachment"`. `vector_search_entities`,
  `hybrid_search`, `semantic_search`, and `vector_search_by_entity` accept a
  `filter: { "kind": "…", "type": "…" }` object: `kind` limits the owner kind,
  and `type` matches the live parent type for attachments. Both apply before
  ranking.
- **`includeChunks`.** The same four tools accept `includeChunks: true`; each
  result row then carries its best matching chunk — `kind`, the reassembled
  `text`, and `score`.
- **Exact snapshot search.** The query is compared against every chunk in the
  serving snapshot, ranked by the profile's metric. The 1.x ANN backends and
  their `--vec-*`, `--ivf-*` and `--tq-*` knobs are gone.

- **The server embeds.** With a build that has the `indexer` feature and a
  serving `[indexer]` profile, the indexer worker embeds every chunk on write,
  and `semantic_search` embeds the query text with the same model — no embedding
  service on the client. `semantic_search` is hidden from `tools/list` when the
  feature or a serving profile is missing, while the other vector tools remain
  visible.
- **One tool needs no vector from you.** `vector_search_by_entity` uses the
  named entity's identity chunk as its query (`excludeSelf` drops the entity
  itself, default `true`), so more-like-this works from chat directly.
- **Semantic search** — `vector_search_entities` takes a client-computed
  `embedding` (at the serving profile's dimension) and returns the nearest
  owners, optionally narrowed by `filter`.
- **MMR diversification** — `vector_mmr_search` balances relevance against
  novelty (Maximal Marginal Relevance), suppressing near-duplicate hits during
  RAG context selection. It also takes a client `embedding`.
- **Hybrid search** — `hybrid_search` takes `queryText` **and**
  `queryEmbedding`: the FTS5 half matches the text, the vector half scans the
  snapshot, and Reciprocal Rank Fusion fuses the two rankings. Entity rows get a
  graph-centrality boost whenever the mirror holds nodes; there is no flag to
  disable it.

### The vector tools are missing from `tools/list`

The Indexer **role** is not what exposes these tools. `--role indexer` starts
the embedding worker; the tools appear only when the **category** is enabled
(`--enable-vectors` or `--enable-all`), in the startup log line `Tool
categories enabled: …`. And on a server that carries credentials, the list is
filtered **per caller** — a static bearer token holds
`--static-bearer-scopes`, and an issued OAuth token holds exactly the scopes
the human approved, never more. A principal whose `scopes` entry lacks
`vectors` sees none of them, whatever the server enables, and a token never
gains a scope after issue: refresh keeps the original grant's set, so the
connector must authorize again. `semantic_search` needs a serving profile on
top of the other gates (above). The deployed-connector case, with the checks:
[`docs/runbooks/oauth-deployment.md`](docs/runbooks/oauth-deployment.md#8-the-connector-sees-fewer-tools-than-the-server-enables).

### Tuning

All need `--enable-vectors`:

| Flag | Default | Meaning |
|---|---|---|
| `--embedding-dims` | `384` | Startup dimension default for the main store. The serving profile owns the dimension that actually validates chunk rows |
| `--code-embedding-dims` | `768` | Code vector length, for `code_embed` and `code_semantic_search` |

The 1.x ANN knobs are gone with the ANN backends: `--vec-index`, `--vec-metric`,
`--vec-quantization`, `--vec-connectivity`, `--vec-expansion-add`,
`--vec-expansion-search`, `--ivf-nlist`, `--ivf-nprobe` and `--tq-bits`.
The distance metric comes from the serving `[indexer]` profile, not a flag.

## Configuration reference

With this many switches a long command line stops being readable, so every setting that is not a
secret is also a key in a TOML file.

```sh
mcpmem --config /etc/mcpmem/mcpmem.toml
```

[`mcpmem.example.toml`](mcpmem.example.toml) in the repository root lists every key, all commented
out. A key in `[server]`, `[storage]`, `[tools]` or `[vectors]` shows its default. A key in
`[security]`, `[oauth]`, `[indexer]` or `[workspaces]` has no default, so it shows an example
value instead. Copy the file and uncomment what you need.

- **Precedence, highest first:** a command-line flag, then an environment variable where the
  setting reads one, then the file, then the built-in default. A flag wins even when you pass it
  the same value as the default.
- **A boolean in the file is one-way.** Every `--enable-*` flag and
  `--oauth-trust-forwarded-proto` is a presence flag with no `--no-` counterpart, so the command
  line can turn one on but cannot turn one off. A file that sets `[tools] all = true` is
  therefore authoritative. Treat a file reachable through `MCP_MEMORY_CONFIG` as trusted input.
- **`MCP_MEMORY_CONFIG`** names the file when `--config` does not. There is no implicit search
  path, so a stray `mcpmem.toml` in the working directory can never change a deployment.
- **A named file that does not exist is a startup error**, and so is an unknown key or section.
  A typo fails loudly instead of being ignored.
- **The file never holds a secret.** It names the file that holds one — `auth-token-file`,
  `client-secret-file`, `openai-api-key-file` — so the config stays safe to commit.
- **Sections map to the tables below:** `[server]`, `[storage]`, `[tools]`, `[vectors]`,
  `[security]`, `[oauth]`, `[indexer]`, `[workspaces]`. A key drops the prefix that its section
  already implies. The three prefixes are `--enable-`, `--oidc-` and `--oauth-`. A repeatable
  flag becomes
  a plural key. So `--enable-graph-read` is `[tools] graph-read`, `--embedding-dims` is
  `[vectors] embedding-dims`, `--role` is `[server] roles`, and `--cimd-allowed-domain` is
  `[oauth] cimd-allowed-domains`.

```toml
[server]
memory-file = "/var/lib/mcpmem/memory.mcpmem"
transport = "http"
bind = "0.0.0.0:8080"
roles = ["mcp", "indexer"]

[tools]
graph-read = true
graph-write = true
vectors = true

[vectors]
embedding-dims = 768

[indexer]
ollama-url = "http://127.0.0.1:11434"
```

A `[indexer]` section on a build without the `indexer` Cargo feature is ignored with a warning
rather than an error, so one file can serve several deployments.

### Process and storage

| Flag | Default | Meaning |
|---|---|---|
| `-f`, `--memory-file` | `MEMORY_FILE_PATH`, else a local file | Path to the SQLite database |
| `-t`, `--transport` | `stdio` | `stdio` or `http` |
| `-b`, `--bind` | `127.0.0.1:8080` | Listen address for the `http` transport |
| `-l`, `--log-level` | `info` | Tracing filter |
| `--log-file` | stderr | Append logs to this path instead of stderr; created when absent, never truncated |
| `--role` | `mcp` | Roles to start in this process. See [Runtime roles](#runtime-roles) |
| `--legacy-observations` | off | The deprecated string-observation adapter. Removed in 2.0.0 |
| `--ui` | on (with the `ui` feature) | The built-in web UI at `/ui` and its `/ui/api/*` routes; a build without the feature refuses `--ui true`. `[server] ui = false` turns it off at runtime |
| `--mmap-size` | `67108864` | SQLite mmap size in bytes |
| `--page-size` | `4096` | SQLite page size. Applies to a fresh database only |
| `--cache-size-mb` | `32` | SQLite page cache, in MiB |
| `--busy-timeout-ms` | `5000` | SQLite busy timeout |
| `--wal-flush-ms` | `500` | Interval of the background passive WAL checkpoint. `0` disables it |
| `--lru-cache-size` | `10000` | Entity-metadata cache capacity |
| `--stdio-concurrency` | `8` | Requests dispatched at once on stdio. Set `1` for strict ordering |
| `--read-pool-size` | `4` | Read-only SQLite connections. `0` auto-scales to the CPU count |
| `--durability` | `MCP_MEMORY_DURABILITY`, else `async` | SQLite synchronous mode: `async` or `sync`. See [Durability](#durability) |
| `--config` | `MCP_MEMORY_CONFIG` | TOML configuration file |
| `--legacy-owner-id` | — | Stable identity that owns the memory file during the first workspace migration. It applies only while no workspace registry exists, then the server ignores it. See [Workspaces](#workspaces-isolated-knowledge-graphs) |

### Tool categories

| Flag | Default | Meaning |
|---|---|---|
| `--enable-all` | off | Every category. Overrides the five flags below |
| `--enable-graph-read` | off | Read-only graph tools |
| `--enable-graph-write` | off | Graph mutation tools |
| `--enable-vectors` | off | `vector_*` and `hybrid_search` |
| `--enable-attachments` | off | Attachment tools and the `/ui` attachment routes; the `attachments` scope and workspace grant also apply |
| `--enable-code` | off | The `code_*` tools. Needs the `code` build feature |

### Embedding dimensions

| Flag | Default | Meaning |
|---|---|---|
| `--embedding-dims` | `384` | Startup dimension default for the main store. The serving `[indexer]` profile owns the dimension that actually validates chunk rows |
| `--code-embedding-dims` | `768` | Code vector length, for `code_embed` and `code_semantic_search` |

The ANN knobs of 1.x (`--vec-index`, `--vec-metric`, `--vec-quantization`,
`--vec-connectivity`, `--vec-expansion-add`, `--vec-expansion-search`,
`--ivf-nlist`, `--ivf-nprobe`, `--tq-bits`) were removed in 2.0.0.

### Transport security and OAuth

| Flag | Environment fallback | Meaning |
|---|---|---|
| `--auth-token` | `MCP_MEMORY_AUTH_TOKEN` | Static bearer token for the `http` transport |
| `--auth-token-file` | — | File holding that token. An empty file is rejected |
| `--static-bearer-scopes` | — | Scopes granted to the static token. Defaults to every category |
| `--tls-cert` | `MCP_TLS_CERT` | PEM certificate chain for HTTPS |
| `--tls-key` | `MCP_TLS_KEY` | PEM private key matching the certificate |
| `--public-url` | — | Canonical HTTPS URL of this server. Needed with `--oidc-issuer` |
| `--oidc-issuer` | — | Upstream OpenID Connect issuer. Turns the authorization server on |
| `--oidc-client-id` | — | Client identifier at the upstream provider |
| `--oidc-client-secret-file` | — | File holding the upstream client secret. Omit for a public client |
| `--principals-file` | — | JSON file listing the humans allowed to authorize, and their scopes |
| `--approval-waitlist` | — | Record a refused login for later approval instead of refusing outright |
| `--approval-waitlist-ttl-seconds` | — | How long a waitlist entry lives, from first attempt. `0` disables the TTL sweep; the 25-entry cap always applies |
| `--default-new-principal-scope` | — | A scope a promoted entry starts with. Repeatable; defaults to `graph-read` |
| `--cimd-allowed-domain` | — | A host allowed to serve a client metadata document. Repeatable |
| `--oauth-trust-forwarded-proto` | — | A reverse proxy terminates TLS in front of this server |

### Embedding worker

| Variable | Meaning |
|---|---|
| `MCP_MEMORY_OLLAMA_URL` | Ollama base URL. The worker posts to `<url>/api/embed` |
| `MCP_MEMORY_OPENAI_URL` | OpenAI-compatible embeddings endpoint |
| `MCP_MEMORY_OPENAI_API_KEY` | Its API key. Must be set together with the URL |

These need the `indexer` build feature and the `indexer` role. See
[Configuring the embedding worker](#configuring-the-embedding-worker).

## MCP compliance

Implements [MCP](https://modelcontextprotocol.io) revision **`2025-11-25`** over JSON-RPC 2.0,
via stdio or HTTP.

| Area | Support |
|---|---|
| Transports | stdio, **Streamable HTTP** (POST/GET `/mcp`, SSE) |
| Protocol version | `2025-11-25`, negotiates down to `2025-06-18` / `2025-03-26` / `2024-11-05` |
| `initialize` | version negotiation + `instructions` |
| `tools/list`, `tools/call` | opt-in by category (`--enable-*`) |
| `CallToolResult` | `content[]` + `isError` |
| Auth | optional bearer token on HTTP (constant-time) |
| Capabilities | `tools` |

Tool failures are returned as `CallToolResult`s with `isError: true` (not as JSON-RPC protocol
errors) so the model can read the message and self-correct.

## Data model

```
Entity(name, entityType, observations[])   ──relationType──▶   Entity(...)
```

- **Entity** — a named node with a type (e.g. `person`, `company`, `project`) and its
  observations. Names are unique and case-sensitive.
- **Relation** — a directed edge `(from, to, relationType)`. Traversal is undirected (BFS/DFS
  follow both directions).
- **Observation** — a fact attached to an entity: a `body`, the server-owned `createdAtUs`,
  an optional caller-supplied `occurredAtUs`, and `originEntityName` when a merge copied it.
  See [Observation format (1.0)](#observation-format-10).
- **Embedding** *(`--enable-vectors`)* — a fixed-dimension `f32` vector attached to an entity, plus
  an optional model identifier.

Search uses FTS5 with `unicode61 remove_diacritics 2` tokenization. Names and observation bodies
live in separate external-content FTS5 tables (`name_fts`, `obs_fts`).

## Storage and speed

### SQLite (WAL mode)

| Table | Key | Purpose |
|---|---|---|
| `entity` | rowid | Primary storage; materialized `obs_count`/`out_deg`/`in_deg`; `name_hash` for O(1) routing |
| `observation` | `entity_id` (FK) | 1:N observations per entity |
| `relation` | composite indexes | Directed edges; covering indexes `rel_out`/`rel_in` for index-only scans. A fresh database also gets `UNIQUE INDEX relation_unique_triple`; a database from an older version may not have it |
| `name_fts` / `obs_fts` | `content_rowid` | External-content FTS5 over names / observation bodies |
| `type_dict` | name | Interned entity/relation types with live counts (RAM-loaded) |
| `graph_stat` | key | `WITHOUT ROWID` counters: entities, relations, observations, sequences |
| `chunk_vector` | `(profile_id, kind, owner_kind, owner_id, chunk_index)` | *(`--enable-vectors`)* chunked embeddings: identity, per-observation and relation chunks |

Key pragmas (defaults, all tunable): `page_size=4096`, `journal_mode=WAL`,
`auto_vacuum=INCREMENTAL`, `synchronous=NORMAL`, `cache_size=-50000` (~50 MB), `mmap_size=256 MB`,
`temp_store=MEMORY`, `busy_timeout=5000`. A background `wal_checkpoint(PASSIVE)` runs every
`--wal-flush-ms` to bound the async durability window.

### Caches and indexes

| Cache or index | Purpose |
|---|---|
| SQLite page cache | Caches database pages on each SQLite connection |
| SQLite name-hash index | Resolves a name with its 64-bit hash and text |
| Prepared-statement cache | Reuses compiled SQLite queries per connection |
| Chunk snapshot *(vectors)* | The serving chunk snapshot, exactly scanned per query; republished by the indexer |
| petgraph adjacency *(vectors)* | Directed graph cache for the hybrid-search centrality boost |

### Write batching

Mutations go through a layered write path that collapses transaction count from O(N) to O(1) per
`create_entities` / `create_relations` call: batch existence checks → batch commit → batch FTS
updates → cache invalidation.

### Durability

| Mode | Behavior | Data-loss window |
|---|---|---|
| `async` (default) | Flush to kernel page cache, background sync | Up to ~1 s on power failure |
| `sync` | fsync before every write | Zero |

Three ways set the mode: the flag `--durability sync`, the file key
`[storage] durability = "sync"`, and the environment variable `MCP_MEMORY_DURABILITY=sync`. The
flag and the file key reject an unknown value at startup. The environment variable only warns and
keeps `async`, because a typo there must not stop a restart.

A background task also runs every 5 minutes: WAL checkpoint (TRUNCATE), planner analysis
(`PRAGMA optimize`), and FTS optimization.

## Maintenance: relation integrity

`mcpmem-maintenance` is an offline operator command. It is a separate binary from the
server.

A database that older versions wrote can hold duplicate `(from, to, relationType)` rows.
It can also hold stale counters in `type_dict`, `entity.out_deg` and `entity.in_deg`. A
fresh database gets `UNIQUE INDEX relation_unique_triple` from the base schema. Server
startup never repairs an existing database. Server startup never deletes a row.

Audit first. The audit is read-only:

```sh
mcpmem-maintenance relation-audit --database <path> --format json
```

Repair second:

```sh
mcpmem-maintenance relation-repair --database <path> --backup <new-path> --confirm
```

The repair first makes a verified backup with the SQLite online backup API. It then keeps
the row with the lowest `(created_us, rowid)` for each triple. It then recomputes the
counters. It creates the unique index last.

The repair refuses to run without `--confirm`. It refuses without `--backup`. It refuses
when the backup path exists. It aborts when a relation row has a missing endpoint.

The repair does not detect a running server. Stop the server first. The repair takes the
writer lock, and the server holds its own cached state.

Read [`docs/runbooks/relation-integrity-repair.md`](docs/runbooks/relation-integrity-repair.md)
for the full procedure.

## Benchmarks

The `bench` binary creates a fresh SQLite database with a chain graph. This run
used 1,000 entities, five observations per entity, and 999 relations. The calls
use the in-process `GraphHandle`; MCP and HTTP serialization are not in these
values. The release build ran on a **Mac Studio (Apple M1 Max, 32 GB)**.

A warm row is already in the SQLite page cache. The graph has no process-level
entity cache. Each mutation row has one run because a later call would measure a
changed state or a no-op.

```sh
# Identical in Bash and fish.
cargo run --release --bin bench
cargo run --release --bin bench -- --entities 10000 --obs-per-entity 3
cargo run --release --bin bench -- --help
bench --help
```

`--entities` must be at least 2. `--obs-per-entity` must be at least 1. Use
`--db <path>` to select the temporary SQLite file.

| Operation | Runs | Avg latency |
|---|---:|---:|
| `create_entities` | 1 | 161.111 ms |
| `get_entity` (warm row) | 1,000 | 7.102 µs |
| `create_relations` | 1 | 142.307 ms |
| `get_entity_count` | 1,000 | 2.199 µs |
| `get_relation_count` | 1,000 | 1.994 µs |
| `degree` (outgoing) | 1,000 | 3.979 µs |
| `degree` (both) | 1,000 | 4.072 µs |
| `get_entity` (missing) | 1,000 | 5.155 µs |
| `search_nodes` (name match) | 200 | 75.033 µs |
| `search_nodes` (observation match) | 200 | 119.366 µs |
| `search_nodes` (type filter) | 200 | 592.999 µs |
| `read_graph` (all) | 5 | 86.958 ms |
| `read_graph` (type filter) | 5 | 27.740 ms |
| `open_nodes` (one name) | 100 | 342.091 µs |
| `open_nodes` (five names) | 100 | 142.816 µs |
| `find_path` (first → last) | 200 | 4.420 ms |
| `entities_exist` (10 names) | 200 | 42.521 µs |
| `describe_entity` | 200 | 17.712 µs |
| `entity_type_counts` | 1,000 | 1.871 µs |
| `relation_type_counts` | 1,000 | 1.701 µs |
| `batch_get_entities` (10 names) | 100 | 82.580 µs |
| `neighbors` (depth 1) | 200 | 50.209 µs |
| `neighbors` (depth 2) | 100 | 78.975 µs |
| `export` (JSON) | 10 | 3.901 ms |
| `find_all_paths` (first → third, depth 5) | 200 | 20.536 µs |
| `add_observations` (2 observations) | 1 | 1.176 ms |
| `delete_observations` (1 observation) | 1 | 875.292 µs |
| `upsert_entities` (type and observations) | 1 | 440.542 µs |
| `search_relations` (from) | 200 | 4.831 µs |
| `search_relations` (from and type) | 200 | 5.330 µs |

## Tools

### Knowledge-graph

**Write:** `create_entities`, `create_relations`, `add_observations`, `delete_entities`,
`delete_observations`, `delete_relations`, `upsert_entities`, `merge_entities`, `rename_entity`,
`set_type_description`, `compact`.

**Read:** `read_graph`, `search_nodes`, `open_nodes`, `batch_get_entities`, `get_entity`,
`entity_exists`, `graph_stats`, `search_relations`, `describe_entity`, `degree`, `find_path`,
`find_all_paths`, `extract_subgraph`, `get_neighbors`, `list_entity_types`, `list_relation_types`,
`suggest_taxonomy`, `export_graph`.

**Workspace management:** `create_workspace`, `list_workspaces`, `get_workspace`,
`set_workspace_visibility`, `grant_workspace_access`, `revoke_workspace_access`,
`list_workspace_grants`, `set_default_workspace`, `create_machine_account`,
`list_machine_accounts`, `revoke_machine_account`. See
[Workspaces](#workspaces-isolated-knowledge-graphs).

### Attachments (`--enable-attachments`)

`begin_attachment_upload`, `append_attachment_chunk`, `finish_attachment_upload`,
`cancel_attachment_upload`, `list_attachments`, `get_attachment`,
`read_attachment_chunk`, `get_attachment_page`, `delete_attachment`.
See [Entity attachments](#entity-attachments).

### Vector (`--enable-vectors`)

`vector_search_entities`, `vector_search_by_entity`, `vector_mmr_search`, `hybrid_search`,
`semantic_search`, `vector_refresh_graph_cache`, `vector_store_stats`.

### Code (`--enable-code`)

`code_index`, `code_outline`, `code_search`, `code_get_symbol`, `code_watch`, `code_embed`,
`code_semantic_search`.

## Architecture

```
main.rs → MCPServer { kg, vs: Option<VectorStore> }
  ├── run_stdio()  — newline-delimited JSON-RPC over stdio
  └── run_http()   — MCP Streamable HTTP (axum, POST/GET /mcp)
        ├── crate::ui::attach() — the optional web UI (ui feature + [server] ui flag)
        │     ├── GET /ui, /ui/search, /ui/admin{,/callback} — the built React shell
        │     ├── GET /ui/assets/{name} — one built bundle file (manifest content type)
        │     └── GET/POST /ui/api/* — workspaces, graph, node, expand, relation,
        │           types, search, session, mutations, attachments, admin adapters
        ├── oauth_routes::attach() — the authorization server (--oidc-issuer)
        │     ├── GET  /.well-known/oauth-protected-resource   — RFC 9728 (always)
        │     ├── GET  /.well-known/oauth-authorization-server — RFC 8414 (always)
        │     ├── POST /oauth/register  — RFC 7591 registration (always)
        │     ├── GET  /oauth/authorize — start a login         (feature = "oauth")
        │     ├── GET  /oauth/callback  — the provider answers  (feature = "oauth")
        │     ├── POST /oauth/consent   — the human decides     (feature = "oauth")
        │     ├── POST /oauth/token     — code + refresh grants (feature = "oauth")
        │     └── POST /oauth/revoke    — RFC 7009 revocation   (feature = "oauth")
        └── process_request()
              ├── "initialize"      → protocol version + capabilities
              ├── "tools/list"      → tool list (filtered by enabled categories)
              ├── "tools/call"      → dispatch to handler by name
              ├── "ping"            → null
              └── "notifications/…" → no reply
```

All transports share one transport-agnostic dispatch core (`dispatch_line()` /
`dispatch_http_body()`).

- **Concurrency.** `GraphHandle` uses a `parking_lot::Mutex` writer connection plus a read-only
  connection pool for concurrent reads under WAL. `VectorStore` uses `DashMap` for name↔ID and an
  `RwLock` over the petgraph cache; the managed snapshot is immutable once
  published. Heavy dispatch
  (graph lock + optional fsync) is offloaded to `tokio::task::spawn_blocking` to keep the reactor
  responsive.
- **Authorization.** `--oidc-issuer` makes this process its own OAuth 2.1 authorization server.
  `src/oauth_routes.rs` attaches the routes above and owns the store lock;
  [`mcpmem-oauth`](crates/mcpmem-oauth/README.md) owns every decision behind them — client
  registration, the consent page, token issue, refresh, revocation, validation, the two
  discovery documents, and the per-peer limits. The MCP transport is the **resource server**:
  `src/http.rs` reads the `Authorization` header and resolves an issued OAuth token first, the
  static bearer token second. A refusal there carries a `WWW-Authenticate` challenge that names
  the protected-resource document, so a connector can find the authorization server from a 401
  or a 403. The upstream OpenID Connect provider **only authenticates the human**:
  `mcpmem_oauth::upstream` checks its identity token against the provider's key set, audience,
  expiry and nonce, and nothing else crosses that boundary. Registration, consent and token
  issue all belong to this server. Its tokens are opaque, and the four `oauth_*` tables from
  migration `0004_oauth.sql` hold their digests alone.

### Workspace crates

Each library crate has its own README with the detail for that layer.

| Crate | What it owns |
|---|---|
| [`mcpmem`](Cargo.toml) | The MCP server, the transports, the vector store, the code indexing, and the `mcpmem` and `mcpmem-maintenance` binaries |
| [`mcpmem-core`](crates/mcpmem-core/README.md) | The transactional SQLite graph, the schema bootstrap, the migrations, the change log and the relation repair |
| [`mcpmem-runtime`](crates/mcpmem-runtime/README.md) | The role enumeration, the role parser and the supervisor |
| [`mcpmem-indexer`](crates/mcpmem-indexer/README.md) | The durable embedding worker and its providers |
| [`mcpmem-extractor`](crates/mcpmem-extractor/README.md) | The durable text and PDF extraction worker; PDF rendering needs external Poppler |
| [`mcpmem-webhook`](crates/mcpmem-webhook/README.md) | The durable webhook delivery worker |
| [`mcpmem-oauth`](crates/mcpmem-oauth/README.md) | The OAuth 2.1 authorization server: client registration, consent, the token lifecycle, the discovery documents and the upstream OpenID Connect leg |

### Limits

| Parameter | Limit |
|---|---|
| Max JSON-RPC `/mcp` request body | 16 MiB |
| Max streamed HTTP attachment | 50 MiB (52,428,800 bytes) |
| Max decoded MCP attachment chunk | 1 MiB (1,048,576 bytes); 50 chunks for 50 MiB |
| Attachment workspace budget | 256 MiB (268,435,456 bytes), including pending reservations |
| Name max bytes | 1,024 |
| Observation max bytes | 65,536 |
| Max entities/relations/observations/names per request | 1,000 |
| Max search limit | 1,000 |
| Max neighbor depth | 16 |
| Max `find_all_paths` depth / results | 10 / 100 |
| Max embedding dimensions *(vectors)* | 4,096 |
| Max `topK` *(vectors)* | 100 |
| Max `POST /oauth/register` per minute per peer *(oauth)* | 20 |
| Max requests per minute per peer on the other five OAuth endpoints *(oauth)* | 60 |
| Client name / redirect URIs / URL bytes *(oauth)* | 256 / 8 / 2,048 |

## Development

Install cargo-nextest before the first test. Run the command check after the
install:

```sh
cargo install cargo-nextest --locked
cargo nextest --version
```

The commands below are identical in Bash and fish:

```sh
cargo nextest run --workspace --all-targets # unit + integration tests
cargo clippy --all-targets                   # lint
cargo build --release                        # LTO + fat, opt-level 3
cargo run --release --bin bench              # standalone benchmark; pass --help for flags
```

Before a push, run the [local pre-flight](.omp/AGENTS.md#pre-flight-before-publishing-a-pr).
It runs each Rust test group from CI.

The suite covers protocol handling, every tool handler, CRUD/search/path persistence,
concurrency, fuzzy invariant checks, the chunked vector store and its search tools (vector,
by-entity, MMR, hybrid, semantic), category gating, code indexing across all 11 languages,
durable attachment extraction against a real PDF renderer and fake vision endpoint,
HTTP bearer-token authentication, and the OAuth 2.1 server end to end — discovery,
registration, the upstream login, consent, the token grants, revocation and the startup
refusals.

### Releases

A push to `main` never publishes to crates.io. Publishing happens only for a published
GitHub release, through `.github/workflows/release.yml`.

All seven workspace crates share one version. A tag is `v` plus that version;
`scripts/check-release-version.sh` checks strict semver and matching crate
versions. CI runs it on every push.

The following commands are identical in Bash and fish:

```sh
scripts/check-release-version.sh --registry v2.0.0   # tag, versions, crates.io
gh release create v2.0.0 --target main --notes-file CHANGES.md
```

The workflow runs the gate again. A prerelease tag must carry a
prerelease GitHub release. The commit must be on `main`. Before
any crate is published, each release target installs Poppler, checks
`pdfinfo` and `pdftoppm`, and runs the real-PDF render-to-fake-vision test.
No missing renderer is treated as a skipped test. The workflow then runs
the suite and publishes in dependency order: `mcpmem-core`,
`mcpmem-extractor`, `mcpmem-runtime`, `mcpmem-indexer`, `mcpmem-webhook`,
`mcpmem-oauth`, then `mcpmem`.

A successful release then advances the version on `main`: a candidate advances its
counter (`1.0.0-rc.3` becomes `1.0.0-rc.4`), a stable release advances the patch
(`1.1.0` becomes `1.1.1`). `main` therefore always names the coming version, and the
usual release needs no manual bump. Patch is the smallest claim, so a release that
turns out to carry a feature moves forward to `1.2.0`, instead of a pre-announced
`1.2.0` having to move back. A minor, a major, or the stable release after a
candidate is a human decision: `scripts/set-version.sh 1.0.0`. See
[`docs/runbooks/release.md`](docs/runbooks/release.md).

## Relation to the original project

This project started from [`corporatepiyush/mcp-memory`](https://github.com/corporatepiyush/mcp-memory)
version 5.2.1. The license is Apache-2.0 and stays Apache-2.0. The fork has a separate
name, a separate crate, and a separate version line that starts at 1.0.0. The upstream
project keeps the crate name `mcp-memory`.

## License

Licensed under the [Apache License, Version 2.0](LICENSE). [`NOTICE`](NOTICE) records the
derivation from the original project, as the license says.
