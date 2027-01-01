<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/TabularisDB/tabularis/main/.github/assets/banner-dark.png" />
    <img src="https://raw.githubusercontent.com/TabularisDB/tabularis/main/.github/assets/banner-light.png" alt="tabularis — the database client your AI agent can actually use" width="600" />
  </picture>

  <br/>

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/trino-banner-dark.png" />
    <img src="https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/trino-banner-light.png" alt="Native Trino support" width="600" />
  </picture>
</div>

# tabularis-trino-plugin

<p align="center">

[![Release](https://img.shields.io/github/v/release/TabularisDB/tabularis-trino-plugin?style=flat)](https://github.com/TabularisDB/tabularis-trino-plugin/releases)
![Downloads](https://img.shields.io/github/downloads/TabularisDB/tabularis-trino-plugin/total.svg?style=flat)
[![Release workflow](https://github.com/TabularisDB/tabularis-trino-plugin/actions/workflows/release.yml/badge.svg)](https://github.com/TabularisDB/tabularis-trino-plugin/actions/workflows/release.yml)

</p>

A [Trino](https://trino.io/) driver plugin for [Tabularis](https://github.com/TabularisDB/tabularis),
the open-source database client.

This plugin connects Tabularis to Trino through a standalone Rust executable
that implements JSON-RPC 2.0 over stdio. Browse catalogs, schemas, tables, and
views, then run SQL in the editor or SQL notebooks—including federated queries
across catalogs.

> **Requires Tabularis v0.26.0 or later** for query cancellation support.

**[Start here: Contributing](#start-here-contributing)** — Find a first issue and run the local checks.

## Table of Contents

- [Features](#features)
- [Screenshots](#screenshots)
- [Connection Configuration](#connection-configuration)
- [Installation](#installation)
  - [From the Tabularium registry](#from-the-tabularium-registry)
  - [Manual Installation](#manual-installation)
- [How It Works](#how-it-works)
- [Supported Operations](#supported-operations)
- [Building from Source](#building-from-source)
- [Development and Testing](#development-and-testing)
- [Start Here: Contributing](#start-here-contributing)
- [License](#license)

## Features

- **Catalog and schema browsing** — Discover catalogs, schemas, tables,
  columns, views, view definitions, and view columns visible to the Trino user.
  Schema snapshots list base tables only; views remain available separately.
- **Query execution** — Run SQL in the Tabularis editor and notebooks, including
  federated queries across configured catalogs.
- **Session properties** — Retain Trino `SET SESSION` and `RESET SESSION`
  changes across queries that share a Tabularis session, while isolating state
  by session and connection.
- **Complete results** — Follow Trino's result-page links and preserve row
  order, including when a response page contains no rows. Support requested
  result limits and offsets.
- **Bounded paging** — Each grid page re-runs the SQL and retains only its
  requested rows. The plugin decodes complete Trino HTTP pages, which need not
  align with grid pages. Once an extra row proves there are more results, the
  plugin can skip later HTTP requests. The total is known if the plugin reads
  the terminal HTTP page; otherwise it is unknown. Write statements always
  run to completion.
- **Cancellation** — Send cancellation to Trino through its client protocol
  when Tabularis cancels a running query.
- **Query diagnostics** — Return Trino's query ID, last observed state, states observed
  while collecting pages, client elapsed time, and selected Trino timing/split
  statistics. Trino errors include the query ID, error code/type, and SQL
  location when the coordinator provides them.
- **Exact values** — Preserve NULL, DECIMAL, large integers, ARRAY, MAP, and ROW
  values without silent precision loss.
- **Secure authentication** — Support unauthenticated local development,
  HTTP Basic authentication, JWT/OAuth2 access tokens, and OAuth2 external
  (browser) authentication, for example with Keycloak. Basic authentication
  requires HTTPS. Token and external authentication require HTTPS except on
  `localhost` and loopback IPs such as `127.0.0.1` and `::1`.
- **TLS configuration** — Support SSL modes, a custom CA certificate, an
  optional client certificate/private key pair, and relaxed certificate
  verification (`SSLVerification=CA` or `NONE`) for self-signed deployments.
- **Cross-platform releases** — The release workflow builds for Linux x64/arm64,
  macOS x64/arm64, and Windows x64.

### Session state limitations

The plugin retains Trino session properties delivered through
`X-Trino-Set-Session` and `X-Trino-Clear-Session` for subsequent requests that
share the host-provided `session_id`. State is process-local. When Tabularis
releases an editor session, its retained properties are cleared without
changing other sessions. Closing the plugin process clears all retained state.

Other Trino protocol state is not retained yet: `USE` catalog/schema changes,
role changes, prepared statements, and transaction IDs. Select catalogs and
schemas through Tabularis, use fully qualified names where needed, and do not
rely on multi-query transaction or prepared-statement state persisting between
plugin calls.

The plugin does not expose grid editing, table-management (DDL) actions,
or Visual EXPLAIN in Tabularis. It still submits editor and notebook SQL to
Trino, including statements that modify data or schema if the connected user
has permission. Use Trino access controls to enforce read-only access.
Presto compatibility has not been evaluated.

## Screenshots

![Trino listed and installed in the Tabularis database picker](https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/01-database-picker.png)

![Trino connection form showing the local fixture settings](https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/02-connection-form.png)

![Tabularis explorer showing Trino catalogs, schemas, tables, and views](https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/03-schema-browser.png)

![Ordered Trino query results with 100,000 rows and pagination controls](https://raw.githubusercontent.com/TabularisDB/tabularis-trino-plugin/main/assets/04-table-data.png)

The connection screenshot uses a local test account; the password is masked.

## Connection Configuration

| Tabularis field | Description |
| --- | --- |
| Host | Trino coordinator hostname or URL. Use an `https://` URL for HTTPS. A URL path such as `/trino` prefixes the initial statement submission (`POST /trino/v1/statement`), with or without a trailing slash. Append [connection options](#connection-options) as a query string. |
| Port | Coordinator port. A port written in the Host URL takes precedence; otherwise the plugin uses this field. An explicit port must be an integer from `0` to `65535`, even when the Host URL has a port. For a bare hostname the default is `8080`; a URL with neither port specified uses its scheme default (`80` or `443`). Set `5432` for the local fixture, or the configured HTTPS port (often `443` or `8443`) for a TLS deployment. |
| Database name | Default Trino catalog. Enable multiple database browsing to browse additional catalogs. |
| Username | Trino user. For unauthenticated connections, a blank Username defaults to `tabularis`. With token or external authentication, leave it blank to use the user from the token. |
| Password | Basic authentication requires HTTPS, an explicit nonblank Username, and a nonempty Password. Leave Password blank for a Trino server without authentication, such as a local Docker cluster; Trino rejects passwords over plain HTTP. With `authentication=token`, holds the access token. |
| SSL mode | Disabled, Preferred, Required, Verify CA, or Verify Identity. |
| CA certificate | Optional PEM content or a path to a PEM file. |
| Client certificate/key | Optional PEM content or file paths. Provide both when mutual TLS is required. |

Subsequent result-page requests and cancellation follow the coordinator's
same-origin `nextUri` URLs. A root-relative link such as `/v1/statement/...`
is resolved from the origin root, not under the configured `/trino` prefix.
If the proxy serves Trino only under that prefix, configure it to preserve or
rewrite these links so clients can reach them through the proxy.

The connection-string field is not used. Configure the coordinator and catalog
through the standard connection fields.

The saved connection sets a default catalog, not a default schema. Select a
schema for the query when the editor offers a schema selector, or qualify the
table name in SQL, for example:

```sql
SELECT count(*) FROM memory.demo.types_test;
```

For direct JSON-RPC calls, pass `schema` alongside `query` in the request
parameters. A `schema` field inside the nested connection parameters is ignored.

### Connection options

Trino-specific options are appended to the Host field as a query string, using
the Trino JDBC driver's property names:

```text
https://trino.example.com?externalAuthentication=true
```

For a coordinator using a private CA, provide its PEM in the **CA certificate**
field and leave full verification enabled. Use `SSLVerification=NONE` only
for disposable local testing; it disables server certificate verification.

| Option | Description |
| --- | --- |
| `SSL` | `true` selects HTTPS for a bare hostname. An explicit URL keeps its scheme, even with `SSL=true`; specify `https://` when TLS is required. SSL mode **Preferred** also selects HTTPS for a bare hostname and does not fall back to HTTP. |
| `SSLVerification` | `FULL` (default) checks the certificate chain and hostname; `CA` skips the hostname check; `NONE` accepts any certificate. Implies `SSL=true`. Prefer providing a CA certificate over `NONE`. |
| `externalAuthentication` | `true` enables OAuth2 browser login (Trino `http-server.authentication.type=oauth2`, e.g. Keycloak). On the first request the plugin opens the login page in your default browser and waits for the token. The token is reused for the plugin process lifetime and refreshed when Trino rejects it. Leave the password blank. |
| `externalAuthenticationTimeout` | Seconds to wait for the browser login. Defaults to `110`, below Tabularis' default 120 second plugin call timeout. |
| `accessToken` | A JWT/OAuth2 access token sent as `Authorization: Bearer`. The Host field is stored in plain text, so prefer `authentication=token`. |
| `authentication` | `token` sends the Password field as a bearer access token (stored like a password). `password` and `external` are also accepted. |

Transport selection is separate from certificate verification, which defaults
to `FULL`. If the browser cannot be opened for external authentication, the
login URL is written to the plugin log and included in the timeout error.

## Installation

### From the Tabularium registry

In Tabularis, open **Settings → Plugins**, search for **Trino**, and install it.
The plugin is also listed on the
[Tabularium registry](https://registry.tabularis.dev/plugins/trino).

### Manual Installation

1. Download the archive for your operating system and architecture from the
   [GitHub Releases page](https://github.com/TabularisDB/tabularis-trino-plugin/releases).
2. Extract the archive. It contains the plugin executable and `.tabularium`
   manifest.
3. Copy both files into the Trino plugin directory:

   | OS | Plugin directory |
   | --- | --- |
   | **Linux** | `$XDG_DATA_HOME/tabularis/plugins/drivers/trino/` if `XDG_DATA_HOME` is absolute; otherwise `$HOME/.local/share/tabularis/plugins/drivers/trino/` |
   | **macOS** | `~/Library/Application Support/tabularis/plugins/drivers/trino/` |
   | **Windows** | `%APPDATA%\tabularis\plugins\drivers\trino\` |

4. Restart Tabularis or toggle the Trino plugin off and on in Settings.

For a local development build, use `just dev-install` from this repository.
On Linux, `just dev-install` and `just uninstall` use the same directory rule
as manual installation; an unset, empty, or relative `XDG_DATA_HOME` uses
the `$HOME/.local/share` fallback.

## How It Works

The plugin is a standalone Rust executable that communicates with Tabularis
using **JSON-RPC 2.0 over stdio**:

1. Tabularis starts the plugin as a child process.
2. Tabularis sends newline-delimited JSON-RPC requests through the plugin's
   standard input; the plugin writes responses to standard output.
3. The plugin submits SQL to Trino's `/v1/statement` endpoint, follows each
   `nextUri` until the statement finishes, and sends an HTTP `DELETE` to cancel
   a running statement when requested. Once Trino acknowledges the cancellation,
   the plugin stops waiting for any pending result page.
   If a gateway returns HTTP 502, 503, or 504 during submission, the plugin
   reports that the outcome is unknown instead of resubmitting the SQL. Verify
   whether the statement took effect before retrying.
4. For a paginated request, rows outside the grid page are discarded after
   decoding each HTTP page. If the plugin stops early with a `nextUri` still
   available, it attempts a best-effort `DELETE` and returns `has_more: true`
   and `total_rows: null`. If the HTTP response was already terminal, no
   cleanup is needed and an exact total is available even if `has_more` is
   true. `query_info.state` is the last state observed in the responses, not
   necessarily the state Trino records after cleanup.

Catalog and schema context comes from each connection/request. Catalogs map to
Tabularis databases, and Trino metadata visibility follows the connected
Trino user's permissions.

The stdio transport accepts one JSON-RPC request object per line. Send each request as a single line of JSON, not as a JSON array or a pretty printed multi line object.

## Supported Operations

| Operation | Support |
| --- | --- |
| Connection test | Supported (`SELECT 1`) |
| Catalog discovery | Supported (`get_databases`) |
| Schema discovery | Supported (`get_schemas`) |
| Table and column discovery | Supported (`get_tables`, `get_columns`) |
| View discovery | Supported, including definitions and columns |
| SQL execution | Supported with full response paging, cancellation, and query diagnostics |
| Grid editing and CRUD controls | Not supported in the UI |
| Table-management (DDL) actions | Not supported in the UI; DDL in the SQL editor depends on Trino permissions |
| Visual EXPLAIN | Not supported |
| List server sessions | Supported (`list_server_sessions`); active Trino queries from `system.runtime.queries`, subject to the connected user's Trino permissions |
| Cancel server session | Supported (`cancel_server_session`); cancels an active Trino query by query ID through `system.runtime.kill_query`, subject to permission to kill that query |
| Terminate server session | Supported (`terminate_server_session`); terminates an active Trino query by query ID through `system.runtime.kill_query`, subject to permission to kill that query |
| Presto | Not evaluated |

Server session operations target active Trino queries, not editor sessions, and the host must expose the server sessions capability.

Indexes, foreign keys, and routines are not exposed by this release. The
recognized metadata stubs `get_indexes`, `get_foreign_keys`, `get_routines`,
and `get_routine_parameters` return successful empty arrays; the
`get_routine_definition` stub returns a successful empty string. These
responses do not indicate support for the corresponding metadata. Methods not
implemented as handlers or stubs return JSON-RPC `-32601` (Method not found).

## Building from Source

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install)
- [`just`](https://just.systems/) (optional; runs the common Cargo recipes)
- Docker Compose for the local Trino fixture

### Build and install locally

```sh
just build
just dev-install
```

Or build a release executable directly:

```sh
cargo build --release
```

The binary is written to `target/release/trino-plugin` (`trino-plugin.exe` on
Windows).

### Release dependency caches (maintainers)

Release builds for Apple Silicon macOS and Windows x64 restore exact-match
Rust dependency outputs when available. They always rebuild the plugin from
the tagged checkout, and a missing cache falls back to a cold build. The other
three targets, native macOS tests, and archive validation are unchanged.

To warm the caches, run **Seed release dependency caches** manually on the
repository's default branch, preferably when its dependency and build
configuration matches an upcoming release. An existing exact cache skips the
seed build. The workflow does not run on PRs, pushes, or tags, does not publish,
and removes this package's build outputs before saving.

The key includes the target, runner OS and architecture, Rust/Cargo versions,
Cargo lockfile, build configuration files, and relevant compiler flags.
Source-only changes reuse the key; dependency, toolchain, or configuration
changes can require reseeding. If an entry expires, is evicted, or must be
replaced after an incompatible runner change, let the next release build cold
or delete the affected `release-deps-v1-` cache and reseed on the default branch.
There are no fallback keys or cache writes from release tags.

## Development and Testing

Run the Rust checks:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Start and seed the local Trino 483 fixture, which exposes the `memory` and
`tpch` catalogs:

```sh
(
  if ! docker compose -f fixture/docker-compose.yml up -d; then
    echo "Could not start the Docker fixture." >&2
    exit 1
  fi

  attempt=1
  until docker exec trino-fixture trino --execute "SELECT 1"; do
    if [ "$attempt" -ge 30 ]; then
      echo "Trino did not become ready in time." >&2
      exit 1
    fi
    attempt=$((attempt + 1))
    sleep 2
  done

  echo "Warning: seeding drops and recreates fixture tables and a view. Only run this against a disposable fixture."
  ./fixture/seed.sh
)
```

The fixture maps host port `5432` to container port `8080`. Connect in
Tabularis to `127.0.0.1:5432` with catalog `memory`, username `tester`, and no
password. The in-memory catalog is cleared when the container is recreated;
rerun the seed script after a restart.

The JSON-RPC fixture checks additionally require Bash, Docker Compose, `curl`,
Python 3 (`python3`), and Cargo (from the Rust toolchain). Run them with:

```sh
echo "Warning: this reseeds the fixture and drops and recreates fixture tables and a view. Only run it against a disposable fixture."; ./scripts/e2e-fixture-test.sh
```

Keep port `5433` unused on the test host: the runner uses that fixed port
for a connection check expected to fail. The runner builds the debug plugin
and looks for `target/debug/trino-plugin`; if Cargo uses a custom target
directory, run it with matching paths, for example
`CARGO_TARGET_DIR=/tmp/trino-build PLUGIN_BIN=/tmp/trino-build/debug/trino-plugin ./scripts/e2e-fixture-test.sh`.

| Runner override | Default and behavior |
| --- | --- |
| `TRINO_HOST`, `TRINO_PORT`, `TRINO_USER` | `127.0.0.1`, `5432`, `tester`; connection settings for the plugin checks. |
| `CANCEL_DELAY_SECONDS` | `1`; delay before sending the cancellation notification. |
| `SKIP_CANCEL` | Unset; any nonempty value, even `0`, skips the cancellation check. |
| `CONTAINER` | `trino-fixture`; Docker target for the runner's Trino CLI calls. It does not change the hard-coded `trino-fixture` target in `fixture/seed.sh`. |

See [MANUAL_TEST_PLAN.md](MANUAL_TEST_PLAN.md) for app checks, including
metadata browsing, editor and notebook queries, pagination, cancellation, and
HTTPS/Basic authentication. Stop the fixture when finished:

```sh
docker compose -f fixture/docker-compose.yml down
```

To test OAuth2 external authentication, generate the local TLS files for Trino
unless you already generated them for the HTTPS fixture. The OAuth2 fixture
reuses `fixture/https/certs/https-server.pem`. Certificate generation requires
an `openssl` executable that supports `x509 -copy_extensions copy`:

```sh
./fixture/https/generate-certs.sh
```

If the LibreSSL bundled with macOS does not support that option, install
Homebrew OpenSSL and use the following **instead** of the command above:

```sh
brew install openssl@3
PATH="$(brew --prefix openssl@3)/bin:$PATH" ./fixture/https/generate-certs.sh
```

The Basic authentication fixture also requires a bcrypt-capable `htpasswd`;
OAuth2 does not need it.

Start Trino and Keycloak (Keycloak user `alice`, password `alice`):

```sh
docker compose -f fixture/oauth/docker-compose.yaml up -d
```

For this disposable local fixture only, connect with Host
`https://localhost:8443?externalAuthentication=true&SSLVerification=NONE` and a
blank username and password. This bypasses certificate verification for the
fixture; do not use it for real coordinators. The plugin opens the Keycloak
login page in your browser. Stop it with
`docker compose -f fixture/oauth/docker-compose.yaml down`.

## Start Here: Contributing

New to the plugin? Try one of these starter issues:

| Issue | Where to start | What done looks like |
| --- | --- | --- |
| [#148: Metadata stubs](https://github.com/TabularisDB/tabularis-trino-plugin/issues/148) | [Supported Operations](#supported-operations) | Explain which recognized methods return empty results and distinguish them from unimplemented methods. |
| [#147: Fixture runner docs](https://github.com/TabularisDB/tabularis-trino-plugin/issues/147) | [Development and Testing](#development-and-testing), [`e2e-fixture-test.sh`](./scripts/e2e-fixture-test.sh) | Document the unused port, binary path, and runner overrides. |
| [#168: Metadata filter validation](https://github.com/TabularisDB/tabularis-trino-plugin/issues/168) | [`metadata.rs`](./src/handlers/metadata.rs), [`client_protocol.rs`](./tests/client_protocol.rs) | Reject malformed table filters before contacting Trino and test that valid filters still work. |

The docs tasks don't need Rust or a database. For #168, start with a Rust
regression test against the mock coordinator; no live Trino server is needed.
If a featured issue is closed, see the [open good first issues][good-first-issues].

Read the [contributor quickstart](./CONTRIBUTING.md) for setup and tests.
Draft PRs and setup questions are welcome.

[good-first-issues]: https://github.com/TabularisDB/tabularis-trino-plugin/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22

## License

This project is licensed under the [Apache License 2.0](LICENSE).
