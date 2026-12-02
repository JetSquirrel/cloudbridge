# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **CloudBridge updates itself.** Once a day it checks GitHub for a new
  release, downloads it in the background, and installs it the next time it
  quits — or at once, with Restart to update in Settings → Updates. Every
  download is checked against the checksum GitHub recorded for the release;
  on macOS the app must also carry CloudBridge's Developer ID signature and
  pass Gatekeeper before it is installed. Turn off Update automatically and
  CloudBridge asks GitHub nothing until you press Check now. A copy that
  cannot replace itself (one run from the disk image, say) says a new
  version is out and links to its release page.

### Changed
- **Built on GPUI Kit 0.12.0.** The interface framework moves up from 0.9.1,
  in the app and the web demo alike, and gpui-pre from 0.3.12 to 0.3.15. It
  brings fixes to text input, tables, tooltips and accessibility.
- **Building from source needs Rust 1.100.** gpui-pre 0.3.15 uses
  `str::trim_prefix`, stable since 1.100; the web demo's pinned nightly moves
  to 2026-11-30 for the same reason.

## [0.10.0] - 2026-11-13

Scans that used to come back partial now finish: the scanner moves to corkscrew
`cloudbridge-r5`. The interface is rebuilt on GPUI Kit 0.9.1, the sidebar
carries the app's own icon, and two fixes steady Attribution and ranked lists.

### Changed
- **The sidebar shows the app's icon.** The arch bridge replaces the generic
  pie chart beside the app's name, so the window matches the Dock and the
  tray.
- **Built on GPUI Kit 0.9.1.** The interface framework moves up from 0.8.1,
  in the app and the web demo alike. DuckDB stays at 1.20000.1, which the
  build now names exactly.

### Fixed
- **AWS resource scans no longer come back partial on key pairs, log groups
  and busy CloudFormation accounts.** The scanner is now corkscrew
  `cloudbridge-r5`. A region holding an EC2 key pair or a CloudWatch log
  group failed every time: the key pair was looked up by its id where AWS
  wants its name, and every log group was refused over a trailing `:*` in
  its ARN. Stacks that AWS throttled while being read are now retried
  instead of failing the region.
- **Attribution, and the data-health check on Accounts, failed over untagged
  usage with no exchange rate.** When every untagged charge of a service was
  in a currency the rate table does not convert, the list of largest
  untagged services stopped with "Invalid column type Null" and took the
  page with it. Such a service is now left out of that list, as it has no
  amount to rank by.
- **Rows of equal amount could change places between loads.** Ranked lists
  such as services, tags and resources were ordered by amount alone, which
  left ties to the database. They are now ordered by name within a tie, the
  same way in the app and the web demo.

## [0.9.0] - 2026-11-04

Close the month with evidence: freeze a bill, check it against the provider's
invoice and export a review to share. Insights also flags security groups open
to the internet, and the app is translated into 简体中文 with a new icon.

### Added
- **Reconciliation.** A new page holds each invoice's final total against the
  ledger's authoritative billed cost, or a frozen snapshot, in the invoice's own
  currency. Enter a total or import a CSV, and each month reads as Matched,
  Difference, Cannot verify or Missing evidence, with the breakdown by charge
  category and what to check next. Invoices are stored apart from charges and
  never change them.
- **Security configuration on Insights.** A new read-only section flags AWS
  security groups that open SSH or RDP to the whole internet, with the rule it
  saw and what to check by hand. A group whose inbound rules could not be read
  shows as Not evaluated, and a partial scan says so. Cost findings are
  unchanged, and security findings are never summed with them.
- **Monthly cost review.** Export report on Overview saves a chosen month as
  one self-contained HTML file, ready to print or share: totals and the change
  from last month, top services and regions, business lines, data health, top
  Insights and where the data came from. It says what it leaves out, such as
  missing exchange rates, usage with no amount or an inventory never scanned.
- **Month-end snapshots.** Account detail can freeze a month's bill. A frozen
  copy keeps its charges, totals per billing currency, FX rates and source, and
  no later refresh or import changes it. Freezing a changed bill adds a new
  revision; deleting an account's billing history removes its snapshots too.
  The card compares a revision with the ledger, by currency, service and
  category, and a row opens the charges behind it.
- **Simplified Chinese.** Every page, dialog, the menu bar panel, its tray
  menu and the system notifications are translated into 简体中文, and
  gpui-kit's own components follow along. The language follows the
  system's until one is picked in Settings → Appearance → Language; the
  switch applies at once. The web demo follows the browser's language and
  has a switch in its sidebar footer. Amounts and currencies are formatted
  as before. An alert keeps the language it fired in, and the tray menu
  picks up a new language at the next launch.

### Changed
- **A new app icon.** An off-white arch bridge on black, with three
  turquoise dots above it. It replaces the bar chart over an arc.
  `assets/icon.svg` is the source, and `scripts/generate-icon.py` writes the
  PNG, ICNS and ICO from it.
- **The menu bar and notification-area icon matches.** It is now a solid arch
  bridge with three dots instead of a cloud, redrawn to stay legible at this
  size. While an alert is open, an exclamation mark replaces the dots.
- **Buttons are one size.** Buttons with a border or fill are now one
  height across every page, and refreshing, adding an account and alert
  actions no longer use the black emphasis.
- **Plainer wording.** "Cost workspace", "Local ledger" and other internal
  terms are gone from the sidebar, window title and page captions, and the
  status bar now says when the next refresh is due.
- **Charts carry their own scale.** The Overview, Models and Account detail
  charts have value and date axes, and name their range to a screen reader.
- **Figures say what they measure.** Net totals and before-credits usage are
  labelled as such, an early forecast says how few days it rests on, Models
  and Insights name what a percentage is measured against, and amounts show
  the reporting currency rather than a fixed dollar sign.
- **Alert and allocation links go somewhere useful.** "See the charges" opens
  the alert's service in Query, across months, and "See untagged spend"
  replaces a link to alert rules, which could not allocate anything.
- **Insights findings can be checked.** Each shows its full ID, with a copy
  button, its account, and a link to its charges. Its cards wrap, and it says
  when demo accounts may be behind what it shows.
- **Keyboard and screen readers.** The sidebar and Insights groups can be
  reached and opened from the keyboard, and pages, cards and charts have
  names in the accessibility tree.

### Fixed
- **Editing a budget reset its alert threshold.** Changing the amount put the
  threshold back to 80%. The editor now starts from the saved threshold, and
  only an account with no budget gets the default. The rule form also shows
  the chosen account's budget, or warns that the rule won't fire without one.
- **One account's problem marked its siblings on Accounts.** Anomaly and
  untagged spend badges matched by provider. They now read the account, except
  for an anomaly from a rule that watches a whole provider. An anomaly or low
  balance badge opens Alerts.
- **English left on Accounts and Rules in 简体中文.** The setup hints, form
  notes and the Rules subtitle are translated, and row actions, account links
  and rule switches name their target for assistive technology.
- **Account detail listed other accounts' data-health findings.** It now
  reads only that account's charges, with shares of its usage, and Dismiss
  there covers only that account.
- **Models compared part of a month with all of the last.** Early in a month
  every model read as a large fall. Month to date now compares with the same
  days of last month, as the Overview does.
- **A low balance piled up a card a day.** It is now one alert, kept to the
  latest figures, until it recovers or is dismissed. Older cards for the same
  balance merge into it on the next check.
- **Query failed on Windows.** Every query stopped with an IO error because
  the page opened the ledger file a second time.
- **A chart with one day of data looked empty.** It now shows a marker with
  the date and amount.
- **Totals missing charges said nothing.** The Overview warns when charges in
  the range have no exchange rate and so are not counted.
- **A kept Query result looked current.** It is marked once the SQL or the
  reporting currency has changed since it ran.
- **The Query page highlights SQL.**
- **Text lines up.** An alert's title, figures and actions share one left
  edge, the Overview card links sit under their captions, and the actions on
  the Accounts table hold their columns from row to row.
- **Installing the scanner failed on a dropped connection.** The Insights
  scanner is a download of about 45 MB, and a connection cut partway through
  stopped the install with "io: unexpected end of file". A dropped or
  timed-out download, or a server error, is now tried up to three times. The
  install dialog also gave its size as about 30 MB, and now says about 45 MB.

## [0.8.0] - 2026-10-31

Insights can be extended without a release: rules written in JavaScript
run on the desktop, and a community catalog built from `insights-rules/`
installs them from Settings. Idle NAT Gateways are a new built-in finding.
Resource scans move to corkscrew `cloudbridge-r4`, and a partial scan is
imported instead of refused. On Windows the app no longer opens a console
and carries its own icon.

### Changed
- **Resource scans keep up with corkscrew's latest.** The scanner is now
  corkscrew `cloudbridge-r4`, built from upstream through 2026-10-22. A
  partial scan, which corkscrew now reports when a single describe fails
  (a throttled call, say), is imported instead of refused; Insights then
  calls nothing billed
  missing from it and says why. A scan's refusals are read from its report
  as well as its log, since corkscrew no longer logs the plugin's output,
  and what it could not cover (types the key may not read, features not
  turned on, services read only partly) is listed after the scan.
  Resources carry the creation and modification times corkscrew now
  records; a stopped instance says how long ago it was created, and script
  rules receive `createdAt` and `modifiedAt`.

### Added
- **Idle NAT Gateways on Insights.** A NAT Gateway the bill charges a day or
  more of hours for, while it processed under 1 GB in the period, is listed
  with its cost: about $32 a month each before any traffic. Read from the
  bill's NAT Gateway Hour and Data Processed lines, so it needs no scan. The
  demo bill has one.
- **Insights rules in JavaScript (desktop).** Each `.js` file in the data
  directory's `insights/` folder is one more Insights rule, read again
  whenever the page loads, so a new check needs no release. A rule is an
  ES module that receives the period's bill per resource (with its charge
  lines and matched scan resource) and returns findings; it runs in QuickJS
  with no file or network access, a 64 MiB heap and a two-second limit, and
  a rule that fails is listed on the page with its error. The browser demo
  runs only the built-in rules.
- **Community rules catalog.** Settings has an Insights rules section that
  lists the rules in effect and, on Browse catalog, the community rules
  built from `insights-rules/`: install, update or remove each one. Every
  download is checked against the catalog's SHA-256 before it is written,
  an update never overwrites a rule edited locally without asking, and
  nothing is fetched until the catalog is opened. The first rules find
  load balancers that served no traffic, EBS volumes still on gp2, and
  RDS, Aurora and EKS paying Extended Support.
- **`insights-rules/` for contributors.** Rules are written in TypeScript
  with fixtures; `npm test` type-checks them and runs every fixture, CI runs
  them again in QuickJS, and each merge to `main` publishes the catalog to
  the rolling `insight-rules` release. A rule idea can be filed as an issue
  without writing code.

### Fixed
- **Windows: no console window, and an application icon.** A release build
  starts as a GUI program, so no console opens beside the app (debug builds
  keep theirs for logs). The exe, title bar, taskbar and Alt+Tab show the
  CloudBridge icon instead of the default one.

## [0.7.1] - 2026-10-30

### Fixed
- **0.7.0 quit on launch.** GPUI Kit 0.8.1 brought a GPUI whose
  `KeyBinding::new` no longer accepts the `secondary-` modifier (⌘ on
  macOS, Ctrl elsewhere), so the first shortcut registered, the Query
  page's ⌘Enter, aborted the app before its window opened. The page
  shortcuts (⌘1 to ⌘0, ⌘R, ⌘K) and ⌘Enter are now resolved against the
  host OS when they are bound, and work as before.

## [0.7.0] - 2026-10-29

Model usage is read in FOCUS 1.5's terms: token rows carry
`ConsumedQuantity`, `SkuMeter` and `SkuPriceDetails`, an AWS Data Export
keeps them, the Models page reads tokens by `TokenDirection` and
`TokenCacheAction`, and an OpenAI or Anthropic export records the user and
API key behind the usage. The ledger can be exported as a FOCUS CSV. The
ledger now runs on DuckDB 2.0, and the interface on GPUI Kit 0.8.1.

### Added
- **Token rows in FOCUS 1.5's terms.** FOCUS 1.5 describes an AI model
  API's bill without a column of its own: the token count goes in
  `ConsumedQuantity` with `ConsumedUnit` "Tokens", the provider's meter
  in `SkuMeter`, and the model and the tokens themselves in
  `SkuPriceDetails`: `ModelDeveloper`, `ModelId`, `TokenDirection`
  (Input or Output) and `TokenCacheAction` (Uncached, Read or Write).
  The ledger gains `consumed_quantity`, `consumed_unit`, `sku_meter`
  and `sku_price_details` (schema v7), filled for every OpenAI,
  Anthropic, DeepSeek, Model Studio and Ark row on import, and for the
  rows already in a ledger when it is first opened. The Query page can
  select a model's cache reads with
  `json_extract_string(sku_price_details, '$.TokenCacheAction') = 'Read'`
  instead of matching the provider's meter name.
- **An AWS Data Export keeps FOCUS's description of tokens.** Its
  `ConsumedQuantity`, `ConsumedUnit`, `SkuMeter` and `SkuPriceDetails` are
  read into the ledger, so a row with `ConsumedUnit` "Tokens" (Amazon
  Bedrock's, for one) appears on the Models page, under the `ModelId` its
  details give or else under its product. An export written before FOCUS
  1.5 gives no `TokenDirection`; for a token row, it is read from the
  meter name when the name says which tokens it counts
  ("...-cache-read-input-token-count", "...-output-tokens"), and left out
  when it does not. Not yet checked against a real Bedrock export. A `SkuPriceDetails` or `Tags` column delivered as a
  Parquet MAP is stored as JSON, like the CSV's.
- **Settings, Data, Export as FOCUS.** Writes every charge in the ledger
  to a CSV with FOCUS 1.5 column names, for another FinOps tool to read:
  `BilledCost`, `EffectiveCost` and `ListCost` in the currency each charge
  was billed in, `ChargePeriodStart` and the billing period as ISO 8601,
  `ServiceProviderName` and the rest of the provider columns, and a
  model's tokens as `ConsumedQuantity`, `ConsumedUnit`, `SkuMeter` and
  `SkuPriceDetails`. What CloudBridge adds is in `x_` columns, such as
  `x_CostBasis`. It is not a conformant FOCUS dataset: columns no source
  reports (`ChargeClass`, `PricingCategory`, `ContractedCost`, ...) are
  left out, and a row with no reported amount keeps `BilledCost` empty.
  Desktop only.
- **The user and API key behind model usage, as FOCUS 1.5 records them.**
  An OpenAI export grouped by user or API key, and an Anthropic export
  grouped by API key, keep them in the ledger's new `principal_id`,
  `credential_id` and `requester_details` columns (schema v8): the key's
  published id and display name, never the key itself, which is why
  DeepSeek's masked `api_key` column is not used. The Query page and the
  FOCUS export carry them; months imported earlier gain them when
  imported again or replayed.

### Changed
- **DuckDB 2.0 and GPUI Kit 0.8.1.** The ledger is read and written by
  DuckDB 2.0.0 (the `duckdb` crate's 1.20000 line), with `json` and
  `parquet` still compiled in. A ledger written by an earlier release opens
  unchanged, and remains readable by DuckDB 1.4 afterwards, so going back to
  0.6.0 keeps working. The Query page shows a UHUGEINT past `i128`'s range
  in full and a GEOMETRY as its byte count, and a column that is a bare
  `NULL` (`SELECT NULL`) no longer panics the driver. GPUI Kit 0.8.1 brings
  GPUI 0.3.10 and wgpu 30.
- **Models reads tokens by their FOCUS properties.** A token's class
  comes from `TokenDirection` and `TokenCacheAction` rather than from the
  provider's meter name, and a model is grouped by `ModelId`, so a bill
  that reports FOCUS itself reads the same as an import. Cache writes are
  no longer counted as cache reads: CACHE shows tokens served from the
  cache, writes are part of IN, and the cache-read share and the "Low
  cache utilization" finding divide reads by the whole input side.
  Model Studio's and Ark's token totals, which count input and output
  together, are no longer taken for input: they stay in IN, with a tooltip
  saying so, but no longer raise a cache finding.

### Fixed
- An OpenAI usage export counted cached input tokens twice: its
  `input_tokens` already includes them, and they were stored again as
  cached input. Input is now what is left once the cached tokens are taken
  out, so each token is counted on one row, as FOCUS requires. Months
  imported before this keep the old counts until they are imported again
  or replayed (Accounts, Replay normalization).

## [0.6.0] - 2026-10-26

Azure and Google Cloud join as billing sources: a subscription's actual
cost from Cost Management, and the billing account's BigQuery export.
A command palette reaches every page, account and command from the
keyboard, Attribution's treemap opens a tile one level down, and an
account the background refresh keeps failing on is marked as such.

### Added
- **Settings → Background → Keep running in the menu bar.** On by default,
  as before. Off, the menu bar icon goes at once, closing the window quits,
  and a login launch opens the window instead of starting hidden.
- **Command palette.** ⌘K (Ctrl+K on Windows and Linux), or Search… at the
  top of the sidebar, searches every page, every account and the Reload
  and Add account commands. Each page shows its shortcut beside it, so the
  palette is also the list of keyboard shortcuts.
- **Attribution's treemap opens a tile.** In the Service, Region and
  Category views, clicking a tile, or highlighting it with the arrow keys
  and pressing Enter, splits it one level down: a service into its
  resources, a region or a category into its services. The breadcrumb
  above, Escape or Backspace goes back. The table view follows the same
  level.
- **Accounts marks an account the background refresh keeps failing on.**
  "Failing" sits under its last-fetch time, with the provider's reason on
  hover, and the status bar says how many accounts are failing instead of
  when the others last synced. It clears with the account's next success.
- **Settings → About → Copy system info**, for a bug report: version,
  platform, the settings that change fetching and display, which kinds of
  source are configured, and the data folder's path. No account names,
  keys or amounts.
- **Microsoft Azure.** A subscription's actual cost, read through Cost
  Management's query API as a service principal with the Cost Management
  Reader role: daily, by service and charge type, so a reservation
  purchase or a refund does not read as usage. The form asks for the
  client ID, the secret and the subscription; the tenant is looked up from
  the subscription. `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` and
  `AZURE_SUBSCRIPTION_ID` work with "Use this machine's credentials".
- **Google Cloud.** The billing account's export to BigQuery, read with one
  query per invoice month: daily, by service, SKU, project and region.
  Credits are their own rows, so usage stays gross. The credential is a
  service account key file (or the file `gcloud auth application-default
  login` writes), read at each fetch; CloudBridge keeps only its path.
  `GOOGLE_APPLICATION_CREDENTIALS` works with "Use this machine's
  credentials".
- For a source whose credential is scoped to something other than a region,
  the add dialog's region field is named for it and required: Azure's
  subscription, Google Cloud's export table.

### Changed
- The menu bar title is the month's spend alone. Open alerts put an
  exclamation mark on the cloud icon instead of a count beside the amount;
  the tooltip and panel still give the number.
- Captions no longer join their parts with a middle dot; they read as
  plain text ("October 2026, month to date, reported in USD").
- The background refresh's description says what the 15 minutes is: a
  local check for accounts whose refresh interval has passed, which sends
  nothing to a provider. Each account is still fetched once per interval.
- Overview's data-quality findings sit in a plain card instead of a
  warning-colored panel, drawn like the Accounts page's. The worst three
  show, with "Show all" for the rest, so the spend cards stay in view.
  Each finding's amount appears once, in the amount column, rather than
  again unformatted in its sentence.
- Dismiss on Overview and Accounts is a quiet button rather than a link.
- The background refresh tells a refused key from a passing fault. When a
  provider rejects an account's credentials or permissions, the account
  waits a full refresh interval before the next try instead of 15 minutes,
  doubling; asking again would change nothing. A timeout, throttling or a
  provider outage is still retried after 15 minutes. Either wait ends as
  soon as the account is given new credentials or refreshes from the
  window, so a fixed account is watched again at once.

### Fixed
- Attribution drill-down keeps credits and adjustments visible and reconciles
  the opened level with its parent's net cost, including across accounts.
- Resource drill-down distinguishes accounts and resource IDs; equal names no
  longer merge resources, and renaming a resource preserves its comparison.
- Deleting an account or successfully refreshing it manually clears its
  refresh-failure indicators immediately. Older background results cannot
  restore a cleared failure.
- The app icon had a white square behind it, visible as a rim in the Dock
  and Finder. It is now transparent outside the artwork and sized to
  macOS's icon grid.
- A scheduled refresh and a Refresh press that overlapped could both find
  a period stale and both fetch it, paying Cost Explorer twice. The second
  now waits for the first and finds the period fresh.
- The DeepSeek balance request had no timeout; a stalled one stopped the
  background refresh, for every account, until the app restarted. It and
  the AWS credential test now give up after 30 seconds.
- The web demo showed no icons. It asked for them by a relative URL, which
  the fetch underneath refuses; it now uses the page's absolute address.

## [0.5.0] - 2026-10-08

CloudBridge keeps watching after its window closes: it lives in the menu
bar, refreshes on a schedule and notifies when an alert fires. Cloudflare
joins as a billing source, split per day down to the bucket, Worker,
database and Durable Object behind it; Insights compares the bill with a
resource scan of AWS and Cloudflare; and a refresh that fails no longer
pays for the same bill again and again.

### Added
- **CloudBridge keeps watching with its window closed.** On macOS and
  Windows it stays in the menu bar (notification area) once the window is
  closed; the icon's title is the month's spend, with the open-alert count
  beside it when there are any. Its panel shows the month to date, the
  month-end forecast, the open alerts and the biggest movers, with Refresh
  and Open CloudBridge; Quit is in the panel and the icon's menu. Every 15
  minutes a background schedule fetches the accounts that are due — still
  waiting out the refresh interval, so it costs what a daily Refresh would —
  runs the alert rules, and posts a system notification for each alert that
  fires. **Open at login** (Settings → Background) starts it in the menu bar
  after a restart, without its window. Linux builds have no tray icon and
  still quit with their window; the schedule and notifications run while it
  is open.
- **Cloudflare as a billing source.** An account ID and an API token with
  Account · Billing · Read read the billable usage API, which reports spend
  per service per day — so a Worker or Durable Object that starts looping
  is in the ledger a day later, not on the month's invoice. Cloudflare's
  billing cycle is anchored at the subscription's start; each calendar
  month holds the days inside it. Workers, Durable Objects, R2, D1, KV and
  Workers AI are placed in their FOCUS categories. Pay-as-you-go accounts
  only: the endpoint does not cover Enterprise contracts.
  Usage inside the free allowance is kept, with the consumed quantity
  beside a cost of zero: it is the first sign of a runaway, days before
  the first cent is billed.
- **A Cloudflare bill split by resource.** With Account Analytics · Read on
  the token, each day's bill row — R2 Class A and B operations and
  storage, Workers, D1 rows and storage, Durable Object requests,
  duration, rows and storage — is divided across the buckets, Workers,
  databases and namespaces that used it, in proportion to the GraphQL
  Analytics API's per-resource usage that day. The split rows add up to
  the bill and are marked as estimates; a meter the analytics cannot
  split, or a token without the permission, keeps its row whole at the
  account. Insights' Cloudflare card shows each type's and each
  resource's cost and usage this period, costliest first — the namespace
  behind a runaway, not just "Durable Objects". Only R2's service names
  are checked against a real bill so far; the others follow Cloudflare's
  pricing pages, and a name that does not match is left unsplit.
- **Insights: what to cut, priced from the bill — an optional
  resource-inventory plugin.** A new page compares the bill with a
  resource inventory and lists stopped instances whose volumes still bill,
  idle public IPv4 addresses, unclaimed resources (no owner tag, no
  managing stack or app) and resources billed but missing from the scan,
  each with this period's cost. The inventory comes from
  [corkscrew](https://github.com/JetSquirrel/corkscrew/tree/cloudbridge-dist),
  our fork, installed only when you click **Set up and scan** and confirm:
  a pinned `cloudbridge-rN` build checked against its SHA-256. It scans
  each AWS account read-only, in every default region or the ones you
  choose, and the scan is copied into the ledger's `dim_resource` and
  `inventory_scan` (ledger schema v6); nothing reads corkscrew's own
  database afterwards. Without a scan the page says what it would show.
  Matching a bill row to a resource by its own id covered 99.9% of
  resource-level usage on a real account. ⌘0 / Ctrl+0 opens it, and the
  demo carries a small inventory, so it shows in the browser demo too.
- **Insights scans Cloudflare accounts.** The scanner moves to the fork's
  `cloudbridge-r3`, which adds a Cloudflare plugin: with the account's
  token, a scan lists its zones, Workers, R2 buckets, KV namespaces,
  queues, D1 databases and Durable Object namespaces and objects. The
  token then needs Read on those besides Billing; a scan it is refused
  says whether the token was rejected or which services it could not
  read. Cloudflare resources carry no owner tags, so Insights never calls
  them unclaimed.
- **Insights shows what a Cloudflare scan found.** The resource count is
  split by source, and a source no findings are written for yet gets a
  card of its resources by type — Workers, Durable Objects, R2 buckets, D1
  databases, KV namespaces, zones — rather than only adding to a total.
- **Insights opens by type, then by resource.** Each kind of finding, and
  each source's inventory, is a list of types with their counts and cost;
  a type lists its resources only when opened, fifty at a time. An AWS
  account with 400 unclaimed stacks was 400 two-line rows on one page,
  slow to scroll and hard to read; it is now one row per type.
- **Service categories that mean the same thing on every cloud.** Each
  source's products are placed in FOCUS `ServiceCategory` and
  `ServiceSubcategory` on the way into the ledger: Alibaba Cloud's `ecs`,
  Volcengine's `ecs` and AWS's EC2 are all Compute / Virtual Machines, OSS,
  TOS and S3 are Storage / Object Storage, and Model Studio, Ark and the
  model providers are AI and Machine Learning / Generative AI. AWS's Data
  Exports keep the categories they carry; Cost Explorer rows are placed by
  service name. The Attribution page's Category dimension, and the Query
  page's category template, now compare clouds. A product no mapping knows
  stays uncategorized — read as *Uncategorized*, since *Other* is a FOCUS
  category of its own — and is reported as a data-quality finding naming
  the largest such products.

### Changed
- **`service_category` has one meaning (ledger schema v5).** It used to
  hold a FOCUS category for AWS's export, a product code for Alibaba Cloud
  and Volcengine, and a model name for the OpenAI, Anthropic and DeepSeek
  imports. Product codes now live in `x_service_code` and models in
  `x_model`, beside a new `service_subcategory`; an existing ledger is
  migrated in place on first open, from the columns it already has. The
  Models page groups by `x_model`, falling back to the product code for a
  bill that names no model, so it reads as it did. SQL written against
  `service_category` for models should read `x_model`.

### Fixed
- **A failing refresh no longer buys the same bill again and again.** A
  period was counted as fetched only once it reached the ledger, so a
  fetch the provider answered but the app could not store — a full disk, a
  mapping bug — was repeated by the background schedule every 15 minutes:
  up to 96 Cost Explorer requests a day per period, or a whole month of
  S3 export downloads each time. Such a fetch now waits out the refresh
  interval like a recorded one, and says why it is waiting; Force Refresh
  still retries at once. An account whose refresh fails for any other
  reason is retried after 15 minutes, then 30, doubling up to the refresh
  interval, and a notification says it has stopped refreshing. One period
  failing no longer stops the other from being fetched.
- **An AWS Data Export month that has not changed is not downloaded
  again.** Its files' keys, sizes and ETags are compared with the last
  fetch's first; a month AWS finished delivering costs one listing and a
  manifest read per refresh, not the whole export.
- **Cost Explorer months are read whole.** A month too large for one
  response comes back in pages, and only the first was read, so the rest
  of the month's spend was missing. Every page is now followed — each is a
  billed request — up to 20; a month that runs past that is kept on disk
  and reported, not recorded as complete.

## [0.4.0] - 2026-10-05

The bill arrives more ways and is read more ways: AWS Data Exports straight
from S3, a Models page for LLM token economics, a read-only SQL console,
monthly budgets, a dimension breakdown and data-quality findings — and the
same application runs in a browser as a demo.

### Added
- **A Models page: what each LLM model costs per token.** It groups the
  model providers' rows by model and shows, for the selected range, each
  model's usage cost and its change against the previous period, its input,
  output and cache tokens, its blended cost per million tokens, its cache
  share and its share of model spend, with a daily token chart. Findings
  flag a model that barely reads from cache, one model carrying most of the
  spend, a spend rise that the two periods' token counts put on unit price
  rather than usage, and a model billed with no token metering. Rows that
  carry tokens but no cost count toward the token figures. ⌘9 / Ctrl+9
  opens it, and it runs in the browser demo. Model names inside Alibaba
  Cloud and Volcengine billing-item text are not extracted yet
- **AWS Data Exports (FOCUS 1.2) straight from S3.** An AWS account can
  carry the `s3://bucket/prefix` URI of its CUR 2.0 "FOCUS 1.2 with AWS
  columns" export; refresh then reads the export's objects from the bucket,
  Parquet or gzipped CSV as the export was configured — resource-level
  rows with tags, and no per-request Cost Explorer cost. Only the files
  the period's export manifest names are read, so an export set to
  "create new", which keeps every refresh, still counts a month once.
  Accounts without a URI keep the Cost Explorer channel. A period the
  export has not delivered yet is skipped, never written as an empty
  month, and the downloaded objects live in the raw store so
  normalization replays offline. Each row keeps the linked account it
  was billed under (`SubAccountId` / `SubAccountName`), so a payer's
  consolidated export can be told apart by member account.
- Account form: optional "Data export S3 URI" field for AWS accounts.
- **CloudBridge in a browser.** The same crate now builds for wasm32 as a
  demo: the pages, the view models and the alerting rules are the desktop's
  own code, with an in-memory ledger seeded with the demo bill underneath
  them in place of DuckDB, the provider APIs and the OS keyring.
  `scripts/build-web.sh` builds it, and the docs site publishes it at
  `/demo/` — linked from the navigation, the hero, the download section, the
  FAQ and the install guide. Everything the browser build needs is under
  `web/`: the static shell in `web/site/`, the `smol::unblock` bridge in
  `web/smol-bridge/`
- **Monthly budget rules, with a budget editor on the Rules page.** Budgets
  stop being a stored amount nobody evaluates: a Monthly budgets card holds
  an amount and an alert percentage per account, consumed against what the
  ledger says this month in the reporting currency, and an "Account budget"
  rule kind checks a percentage or an amount threshold against cost to date
  or the month-end forecast. Budget alerts land in the alert centre with
  their own filter chip
- **Cost-anomaly rules can be scoped to one account.** The daily series,
  the dedupe key and the event context all carry the scope, and the breach
  test tolerates an import still in flight — a spike that completed
  yesterday still fires when today has only been partly read
- **A read-only SQL console.** The Query page runs one statement against
  the local ledger — a reading statement only, checked with string literals
  and comments stripped so a `SELECT` naming a `DELETE` column is not
  mistaken for one. A template picker offers starter queries, and a result
  past the row budget is truncated rather than rendered. Desktop only; the
  browser demo does not build the page
- **A period broken down by dimension.** Attribution gains a dimension
  switcher — the tag view it had, plus service, region and service
  category — drawn as a treemap (area is cost, colour is the
  month-over-month change) or as share-bar rows, with a Top resources card
  for the period's costliest resources. The account detail page gains the
  same drill-down at account scope
- **Data-quality findings you can dismiss.** The Accounts page grows a Data
  health card, the Overview a strip under the header, and the account
  detail page its own account's findings: usage whose currency could not be
  converted, usage with no value for the attribution tag, usage with no
  region, and adjustments no charge explains. A finding is dismissed per
  kind and billing period and the dismissal persists; one that no longer
  applies shows again next period

- **Keyboard shortcuts.** ⌘1–⌘9 (Ctrl on Windows and Linux) switch pages
  and ⌘R reloads the current one from the ledger; they work while a text
  field has focus and after a dialog closes
- **A first run that leads somewhere.** An empty Overview offers "Add
  account…" and "Load demo data"; demo accounts carry a pill and the
  Overview a "Clear demo data" notice. Saving an API account fetches its
  bill straight away, and the add dialog explains each source's credential
  with a link to the permissions page

### Changed
- **Deleting an account asks about its billing history.** The delete
  dialog offers "Also delete its billing history", off by default, and says
  what happens either way: kept history still counts in every total. It
  used to be kept silently — the account row and its keyring credentials
  went, its charges and raw payloads stayed and went on counting in totals
  with no account left on the Accounts page to explain them. History an
  earlier delete left behind is listed on the Accounts page under "Billing
  history from deleted accounts", with its months, charge count and usage,
  and can be deleted from there.
- The statistics every backend has to agree on — the run-rate forecast, its
  confidence bands, the period-over-period comparison, the cost-change
  decomposition, the trailing daily average, balance burn and the
  data-quality findings — are one shared `analytics` module rather than a
  copy per backend. The desktop groups its charges in SQL and the browser
  folds over vectors, and from there both compute the same arithmetic from
  the same code, tested once
- The demo bill is likewise one `demo_data` module, so the two seeders write
  the same rows rather than two lists that have to be kept equal by hand
- A cost-change decomposition now ranks buckets of equal swing by name
  instead of by hash order, so the same ledger reads the same way twice
- CI builds the web demo as a required job: `src/ui/`, `app.rs` and
  `alerts.rs` are compiled for both targets, and a change that drops one of
  them fails the build rather than waiting to be noticed
- The web build's nightly toolchain and its icon catalogue are pinned to
  exact versions — the nightly by date (`WEB_TOOLCHAIN` in
  `scripts/build-web.sh`), the icons to what `Cargo.lock` resolved
- Day-grain reads no longer aggregate the whole normalized view on every
  load: a `daily_cost_rollup` table (ledger schema v3) keeps the same
  numbers, refreshed for the period an ingest touched and rebuilt in full
  when the reporting currency changes or the demo bill is seeded or cleared
- The window opens before the stores do, and each page loads on its first
  visit rather than all at once at startup
- Refresh skips accounts that have no API instead of reporting them as
  failed, and AWS AccessDenied and DataUnavailable errors say what to fix
- The declared minimum Rust is 1.95 (`rust-version`). The 1.75 it said
  before was never buildable: the locked `gpui-pre` uses
  `std::hint::cold_path`, stable since 1.95

### Fixed
- The spend chart's fill closes along its bottom edge instead of cutting a
  diagonal wedge back to the first point, and a spike no longer drags the
  curve below the zero days beside it
- The Overview's movers table no longer runs its change column into the
  DRIVES column
- Solid accent buttons render solid rather than as a pale wash under white
  text

### Security
- rustls is upgraded past RUSTSEC-2026-0285 (TLS 1.3 handshake messages
  accepted across encryption level boundaries), reached through ureq, the
  desktop sync HTTP client; quick-xml, which parses the S3 export channel's
  XML, is upgraded past RUSTSEC-2026-0194 and -0195. The browser build
  compiles neither

## [0.3.2] - 2026-09-16

### Fixed
- DuckDB's json and parquet extensions are compiled into the binary
  (`features = ["bundled", "json", "parquet"]`) instead of being autoloaded
  at runtime. A signed macOS build cannot map an extension signed by another
  team — library validation fails with "different Team IDs" — and a CI
  runner with no route to the extension repository cannot download one at
  all, which is how the Parquet re-read in `cloud::raw` failed there

## [0.3.1] - 2026-09-12

A consistency pass over the whole interface: one shared set of cards,
buttons, pills and table headers in place of per-page copies that had
already started to drift — and a signed, notarized macOS build.

### Changed
- Every page now draws from the same theme components — cards, page and
  section titles, stat cards, table headers, primary/outline/danger
  button variants, pills and the range control each have exactly one
  definition. Settings, the last page still hand-rolling its own styles,
  is rebuilt on them
- Amount, relative-time and change-percent formatting are single shared
  implementations; the four diverging copies are gone
- "Biggest movers" ranks by the size of the change rather than the size
  of the spend — a large but flat service no longer holds the list
  forever
- Refresh is the primary action on the Overview; Force Refresh, the
  expensive one, is demoted to a secondary button
- The account detail page merges its SPEND / USAGE / CREDITS cards into
  one SPEND card that breaks the total down in a line
- Terminology is unified on "Unallocated" where the UI previously mixed
  it with "Untagged"
- Docs site: duplicate "How it works" heading renamed, repeated
  explanations deduplicated, hardcoded colors moved into the design
  tokens, and the navigation's left edge aligned with the content
- macOS release builds are now signed and notarized in CI

### Fixed
- Accounts state column no longer gives Healthy the brightest badge
  while Anomaly and Low balance render as plain text — severity now
  decides prominence
- Critical alerts are at least as prominent as warnings; warning yellow
  and alert red are reserved for actual alerts, not neutral labels
- Delete actions and delete confirmations use the danger style; alert
  action buttons are styled by what they do, not by their position, so
  Dismiss can never become the primary button
- A failed toggle or delete on the Rules page no longer replaces the
  whole rule list with an error banner — errors sit inline above the
  list, with a Retry button
- The status bar's freshness dot reflects whether the next fetch is due,
  rather than merely that a sync once happened
- "Resolved this month" shows the date an alert was resolved, not the
  date it was raised
- Yen amounts no longer display meaningless decimals
- Theme and refresh-interval changes no longer fire a redundant
  "Settings saved" banner, and the banner that remains sits under the
  page title where the action happened

## [0.3.0] - 2026-09-11

The release that gives the ledger a second way in and a face worth
reading. Bills you downloaded from a console import into the same
`fct_charge` rows a fetch produces; the Overview stops confusing what a
credit covered with what was consumed; and the interface is rebuilt on
GPUI Kit at desktop density.

### Added
- **Bill file import** — a second channel into the ledger, beside the
  billing APIs. A bill export downloaded from a provider's console is
  parsed into the same `fct_charge` rows a fetch produces, so an imported
  month is indistinguishable downstream from a fetched one.
  - **Alibaba Cloud bill detail (账单明细)** — the finer of its two
    channels. `QueryBillOverview` reports one row per product per month,
    so Model Studio (百炼) arrives as a single figure; the export carries
    the billing item, the instance and the usage quantity, so the same
    month becomes one row per model and `pricing_unit` finally holds
    `Tokens`
  - **Volcengine bill detail (账单明细)** — new source, added for Ark
    (火山方舟), which the bill reports per endpoint and token type
  - **OpenAI cost or usage export** — new source; spend is attributed to
    the project, recorded as `billing_account_id`
  - **Anthropic (Claude) cost or usage export** — new source; spend is
    attributed to the workspace, and cache reads and cache writes stay
    separate priced units rather than being folded into an input total
  - A **usage** export carries token counts and no money. Those rows are
    recorded with `billed_cost` NULL and `cost_basis = absent`: pricing
    them at list would put a number in `billed_cost` that nobody was
    charged. A **cost** export keeps a quantity only where exactly one
    token column is filled in, since input and output tokens are priced
    differently and their sum is not what the amount was charged for
  - One file may span several months; each is imported as its own
    whole-period replacement. An import therefore **replaces** the months
    it covers rather than adding to them — the export is the provider's own
    bill, so adding it to an API reading of the same month would double the
    total
  - Imported files are copied into the raw store under the same
    Hive-partitioned layout as fetched payloads, so a mapping fix replays
    from the copy CloudBridge kept
  - Column names are matched through alias lists covering the Chinese
    console, the English console and each provider's API field names. A
    column that matches nothing is an error naming the columns the file
    does have — none of these exports is a documented file format
  - Non-UTF-8 files are refused with the instruction that fixes them,
    rather than decoded on a guess that would mangle every name in the bill
- A source can now exist without a billing API. Volcengine, OpenAI and
  Anthropic ask for no credentials, and the dashboard does not try to
  refresh them over the network
- `ingest_batch.channel` records whether a period was fetched or imported
  (ledger schema v2, an additive column; an existing ledger is migrated in
  place and its rows read as fetches). An imported month is never replaced
  by an automatic fetch, **including under Force Refresh** — the export is
  the finer reading, and force means "do not trust the freshness window",
  not "discard what I imported". Re-import to update it
- **DeepSeek bill import** — its billing API reports a balance and nothing
  about what the spend was for, so the console's usage download is the
  source's entire view of what it went on: one row per day per model, in
  CNY. The console hands out a **zip**, and the zip imports as it
  downloaded — CloudBridge reads the `cost-*.csv` in it and refuses
  `amount-*.csv`, whose `amount` column is a token count that read as money
  would book 10,787 tokens as ¥10,787
- **An Overview you can set the range of.** MTD, the rolling last 30 days,
  or the last 12 calendar months, as a segmented control in the header;
  every number, chart and ranking on the page is computed for the window
  you picked
- **Gross usage beside the net total.** The headline stays net, but the
  change percent, the chart, "Where it went" and the movers all run on
  `charge_category = 'Usage'`: an account whose usage is fully offset by
  credits nets to ≈ $0, and trends computed on that base are noise. The
  usage and credit buckets are shown next to the total that hides them
- **Demo data**, in **Settings → Demo data**: three accounts and twelve
  months of realistically-shaped fake ledger, loaded and cleared with a
  button, so the app can be reviewed and demonstrated without an empty
  shell or a real bill. Everything demo is keyed under a `demo-` prefix;
  demo accounts carry no credentials and are skipped by refresh, so no
  demo row ever reaches a provider API
- **"Resolved this month"** on the Alerts page keys on when an event was
  resolved, not when it was raised (application schema v6 adds
  `alert_event.resolved_at`; an existing database gains the column in
  place). Events that closed before the stamp existed carry none and drop
  out of the list rather than being filed under a month that would be a
  guess
- **Account detail page** — an account name on the Accounts page is now a
  link: one account's daily or monthly usage trend with the same MTD /
  30d / 12m range control as the Overview, a net/gross/credits stat row,
  and a per-service table with each service's share and its change against
  the comparison window
- **The trend charts answer the mouse.** Hovering snaps to the nearest
  point and draws a guide line, a dot, and a tooltip with the bucket's
  date and amount. The hover machinery is a shared component
  (`chart::ChartHover`), used by the Overview and the account page alike

### Changed
- **The refresh interval is 24 hours, and configurable.** It was a fixed 6
  hours. A provider's bill does not move faster than a day in any way worth
  paying for — Cost Explorer bills per request — so the default is now a
  day, changeable in **Settings → Refreshing** (6, 12, 24 or 48 hours).
  `AppConfig::refresh_interval_minutes` was persisted and never acted on;
  it is replaced by `refresh_interval_hours`, and the rename is deliberate
  rather than a change of unit — reading the stored 60 as a *minute* window
  would have quietly moved every existing install to refreshing hourly. An
  old config starts at the new default and keeps every setting the user did
  choose
- Alibaba Cloud's API normalizer and both bill-detail parsers now share one
  decomposition of a "gross, deductions, net" bill line, so a credit is
  labelled identically whichever channel it arrived through and the two
  reconcile against each other
- **The interface is built on [GPUI Kit](https://crates.io/crates/gpui-kit)
  0.6**, one dependency in place of `gpui` + `gpui-component` +
  `gpui-component-assets`. The tree-sitter grammars stay off: a cost
  dashboard does not need a syntax-highlighting stack compiled into it
- **Desktop density.** A 13px base font and a 6px card radius, applied at
  the application level over whatever a theme file ships, because this is a
  dense data tool and the framework defaults read as web-sized in a desktop
  window. Sizes are rem-derived, so the interface scales with the base font
- The sidebar's sync card is now a **status bar** along the bottom of the
  window — one muted line, in the desktop convention, instead of a card
  competing with the navigation for the eye
- **Credentials are one keychain item per account, not two.** On macOS each
  keychain read can raise a password prompt, and a refresh that fetches
  several periods was making one read per period per key. The pair is now a
  single item, read once per session and cached in memory; a pair still
  stored in the old two-entry form is migrated on first read
- Settings writes and the currency switch run **off the UI thread**, with
  the controls that would race them disabled while one is in flight. A
  failed save is shown in its own color, so it cannot be mistaken for a
  saved one; if the ledger rebuild fails, the currency selection is put back
  to match what the ledger still shows
- Amounts adapt their precision instead of rounding sub-dollar spend to
  `$0`: whole units from 100 up, two decimals from a cent up, and `<$0.01`
  below a cent
- A slow page load can no longer clobber a newer one — each load carries a
  generation and a late result is discarded
- Per-account actions (validate, delete, import) disable their own row's
  button while in flight, and a result whose account was deleted meanwhile
  is dropped rather than reported against a row that is gone

### Fixed
- The warning badge was tinted green. Warnings are yellow
- `usize::MAX` as "every row" wrapped to a negative SQL `LIMIT`, which
  DuckDB refuses outright
- The Sankey with more than a handful of services per provider read as
  crossing ribbons: each provider now keeps its top five services and
  merges the tail — tag breakdown included — into one `Other` node, and
  every column stacks largest-first so the thick flows sit low and
  parallel. Nodes too thin for a text line no longer wear a label that
  spills over their neighbors
- The selected filter chip on the Alerts page paired a foreground token
  with a background it was not designed for, which rendered its label
  invisible in any theme where the two coincide
- The Accounts page's bottom cards could push past the viewport on a long
  raw-store path (a flex child without `min_w_0` cannot shrink below its
  content), and a 96px source column wrapped "Amazon Web Services" onto
  three lines
- `cargo audit` is clean again: eighteen advisories closed by targeted
  upgrades — bytes, h2, quinn-proto, rustls-webpki, tar, time, quick-xml
  (0.30 and 0.37 both gone; the tree carries 0.41 alone), and rkyv, which
  left the tree entirely when rust_decimal moved to 1.43

## [0.2.0] - 2026-09-01

The release that turns a multi-cloud cost viewer into a ledger. Charges
from every source land in one FOCUS-shaped fact table, raw payloads are
kept so a mapping fix costs nothing to replay, and a total is finally a
single currency. See [docs/roadmap.md](docs/roadmap.md) for what comes
next.

### Added
- **FOCUS billing ledger** (roadmap P0/PR2)
  - New `billing.duckdb` with `fct_charge`, `ingest_batch`,
    `fct_balance_snapshot` and `dim_fx_rate`, named after
    [FOCUS](https://focus.finops.org/) columns
  - Transactional whole-period replacement keyed by
    (source, account, billing period), with deterministic charge ids so a
    repeated ingest of an unchanged bill is a no-op
  - Amounts stored in the currency they were billed in; conversion is left
    to a view (PR6)
- **Raw payload store** (roadmap P0/PR3)
  - `fetch` persists provider responses unchanged as Hive-partitioned
    Parquet under `raw/provider=…/account=…/billing_period=…/batch=…/`,
    the same layout a bill export bucket uses
  - `normalize` is a pure function from a stored batch to FOCUS rows, so
    billing logic is testable from a recorded response and a mapping fix
    replays payloads on disk instead of paying for another fetch
- **AWS charges land as FOCUS rows** (roadmap P0/PR4)
  - One Cost Explorer call now carries `UnblendedCost`, `AmortizedCost` and
    `UsageQuantity`, grouped by service and record type
  - `charge_category` comes from the record type, so credits, refunds,
    taxes and support fees are each labelled as themselves instead of all
    reading as usage; amounts keep their sign
- **Alibaba Cloud and DeepSeek land in the ledger** (roadmap P0/PR5)
  - Each Alibaba Cloud voucher, coupon and discount becomes its own
    `Credit` row beside a gross usage charge, so a product's rows sum to
    what was actually charged; an unexplained gap becomes one `Adjustment`
    row instead of vanishing
  - DeepSeek balances are recorded as snapshots, and a rise in the
    topped-up balance between observations is derived as a `Purchase`
- **The dashboard reads the ledger** (roadmap P0/PR6)
  - Totals come from `v_charge_normalized`, which converts each charge at a
    rate dated no later than the charge itself, so cross-cloud figures are
    in one currency instead of adding dollars to yuan
  - Reporting currency is a setting; switching it rebuilds a view and
    rewrites nothing
  - Charges in a currency no rate covers are reported on the dashboard
    rather than being counted at par
- **DeepSeek Integration**
  - DeepSeek API integration for balance queries
  - Display account balance instead of cost for DeepSeek accounts
  - Balance breakdown showing granted and topped-up balances
  - Support for multiple currencies (CNY, USD)
- **Billing source registry** (roadmap P0/PR1) — a source is a table row
  with a capability descriptor, not an enum variant with five `match` arms
- **Reporting currency setting**, with a built-in dated rate table
- **Project roadmap** at `docs/roadmap.md`, and a rebuilt documentation
  site

### Changed
- The response cache tables are gone (application schema v2). A refresh
  checks when a period was last ingested, which the ledger already records
- A billing source only fetches and normalizes now; `get_cost_summary` and
  `get_cost_trend` are gone, along with the per-call trend fetch — the
  trend chart reads rows the refresh already stored
- `CloudService` is now `BillingSource`, with `fetch` and `normalize` split
  apart: the first touches the network and interprets nothing, the second
  interprets and touches nothing
- An unknown source id is skipped with a warning instead of being read as
  AWS
- Application database is versioned and rebuilt at schema v1: the dead
  `cost_data` table and the credential columns are gone, `provider` is now
  `source_id`, and accounts and budgets are carried across
- A refresh now ingests the current and previous billing period in two
  Cost Explorer calls, where the dashboard previously made three
- Alibaba Cloud's trend window covers two billing periods rather than
  seven days, because its bill overview reports one row per product per
  month
- macOS ships as a `.dmg` holding `CloudBridge.app`, ad-hoc signed, rather
  than a zipped bare executable that Finder took for a document

### Fixed
- **Cross-cloud totals no longer add dollars to yuan.** Every amount on
  the dashboard is converted through `v_charge_normalized` at a rate dated
  no later than the charge
- A DeepSeek balance is no longer counted as a month's spend
- Dark Mode switch actually changes the theme
- Version display in Settings, and the refresh-interval row that did
  nothing is gone
- Illegible active item in the sidebar

### Security
- Credentials live in the OS keyring only. The v1 migration moves any that
  were still in the database and drops the columns that held them
- Raw billing payloads are written to a local directory and nowhere else

## [0.1.2] - 2026-02-13

### Added
- GitHub Pages documentation site

### Changed
- macOS release artifact is packaged as a zip

### Fixed
- AccessKey input on the account form ignored what was typed into it
- Download links for artifacts the release never built

## [0.1.1] - 2024-12-10

### Added
- Initial release preparation
- Comprehensive documentation

## [0.1.0] - 2024-12-03

### Added
- **AWS Integration**
  - AWS Cost Explorer API integration with manual AWS Signature V4 signing
  - Current/previous month cost comparison
  - Per-service cost breakdown
  - 30-day cost trend visualization

- **Alibaba Cloud Integration**
  - Alibaba Cloud BSS API integration with HMAC-SHA1 signing
  - Bill overview and instance bill queries
  - Per-product cost breakdown
  - Monthly cost trend visualization

- **Dashboard**
  - Cost overview cards with month-over-month change
  - Account-level cost summaries
  - Expandable service-level details
  - Cost trend charts with statistics

- **Account Management**
  - Add/remove cloud accounts
  - Credential validation before saving
  - Support for AWS and Alibaba Cloud

- **Data Management**
  - DuckDB local storage
  - AES-256-GCM credential encryption
  - 6-hour intelligent caching
  - Force refresh capability

- **User Interface**
  - GPUI-based modern desktop UI
  - Dark theme
  - Responsive sidebar navigation
  - Settings panel

### Security
- All credentials encrypted at rest using AES-256-GCM
- No network transmission except direct cloud API calls
- Local-only data storage

### Known Issues
- Windows only (macOS/Linux support planned)
- Requires Windows SDK for building (fxc.exe shader compiler)

---

## Version History

- **0.5.0** - Menu bar and background alerts, Cloudflare split by resource, and Insights for AWS and Cloudflare
- **0.4.0** - AWS Data Exports from S3, a Models page, a SQL console, budgets, and a browser demo
- **0.3.2** - DuckDB's json and parquet extensions compiled in, fixing signed and offline builds
- **0.3.1** - One shared set of theme components, and a signed, notarized macOS build
- **0.3.0** - Bill file import, a range-selectable Overview, and a GPUI Kit interface
- **0.2.0** - DeepSeek support, and a FOCUS billing ledger behind the dashboard
- **0.1.2** - Documentation site and packaging fixes
- **0.1.0** - Initial release with AWS and Alibaba Cloud support
