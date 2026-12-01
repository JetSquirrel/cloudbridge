//! The domain types both data backends are written against.
//!
//! The desktop reads charges out of DuckDB and the web demo reads them out of
//! memory, but a charge is a charge either way. Keeping the shapes here — and
//! not inside either backend — is what lets the pages, the view models and
//! the alerting rules be compiled for both targets without knowing which
//! storage is underneath them.
//!
//! The same goes for what a read hands back: the summaries, forecasts and
//! findings a query returns belong to the question, not to the store that
//! answered it, so the result types live here too.

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// What kind of charge a row is, in FOCUS terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeCategory {
    Usage,
    Purchase,
    Credit,
    Tax,
    Adjustment,
}

impl ChargeCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Usage => "Usage",
            Self::Purchase => "Purchase",
            Self::Credit => "Credit",
            Self::Tax => "Tax",
            Self::Adjustment => "Adjustment",
        }
    }

    /// The category a stored value names.
    pub fn from_stored(value: &str) -> Option<Self> {
        match value {
            "Usage" => Some(Self::Usage),
            "Purchase" => Some(Self::Purchase),
            "Credit" => Some(Self::Credit),
            "Tax" => Some(Self::Tax),
            "Adjustment" => Some(Self::Adjustment),
            _ => None,
        }
    }
}

/// How much weight the amount on a row carries.
///
/// Keeps authoritative bills, unit-price-derived amounts and pure usage
/// records in one table without anyone mistaking a shadow cost for money
/// actually spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostBasis {
    /// Straight from the provider's bill.
    Authoritative,
    /// Computed from usage and a unit price.
    Derived,
    /// A projection or an allocation.
    Estimated,
    /// Usage with no amount attached; `billed_cost` is NULL.
    Absent,
}

impl CostBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Authoritative => "authoritative",
            Self::Derived => "derived",
            Self::Estimated => "estimated",
            Self::Absent => "absent",
        }
    }

    /// The basis a stored value names.
    pub fn from_stored(value: &str) -> Option<Self> {
        match value {
            "authoritative" => Some(Self::Authoritative),
            "derived" => Some(Self::Derived),
            "estimated" => Some(Self::Estimated),
            "absent" => Some(Self::Absent),
            _ => None,
        }
    }
}

/// How a period's rows reached the ledger.
///
/// Recorded because the two channels are not interchangeable. A bill export
/// the user imported is the provider's own bill at instance level; an
/// automatic API refresh of the same month is coarser, and would replace it
/// with less.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Fetched from the provider's billing API.
    Api,
    /// Imported from a bill export the user downloaded.
    File,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Api => "api",
            Self::File => "file",
        }
    }

    /// The channel a stored value names.
    ///
    /// Anything unrecognized — including the NULL a row written before the
    /// column existed reads as — is an API fetch, which is what those rows
    /// were.
    pub fn from_stored(value: Option<&str>) -> Self {
        match value {
            Some("file") => Self::File,
            _ => Self::Api,
        }
    }
}

/// The unit of replacement: one account's charges for one billing period.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeriodKey {
    /// Registry `SourceId`, stored verbatim.
    pub provider: String,
    /// Our `cloud_accounts.id`, not the provider-side account number.
    pub account_id: String,
    /// `YYYY-MM`.
    pub billing_period: String,
}

impl PeriodKey {
    pub fn new(
        provider: impl Into<String>,
        account_id: impl Into<String>,
        billing_period: impl Into<String>,
    ) -> Self {
        Self {
            provider: provider.into(),
            account_id: account_id.into(),
            billing_period: billing_period.into(),
        }
    }
}

/// One row of `fct_charge`, minus the columns that come from the
/// [`PeriodKey`] it is written under.
#[derive(Debug, Clone)]
pub struct Charge {
    pub charge_period_start: DateTime<Utc>,
    pub charge_period_end: DateTime<Utc>,
    pub charge_category: ChargeCategory,
    pub cost_basis: CostBasis,
    pub billing_currency: String,
    /// Provider-side account, when it differs from the credential's own.
    /// For an AWS export this is the payer, the same on every row.
    pub billing_account_id: Option<String>,
    /// The account the resource ran in, beneath the billing account: an
    /// AWS payer's export reports each linked account here. Resource ids
    /// are only unique within one, so this is half of a resource's key.
    pub sub_account_id: Option<String>,
    pub sub_account_name: Option<String>,
    pub charge_description: Option<String>,
    pub service_name: Option<String>,
    /// FOCUS `ServiceCategory` — only a value the specification allows, or
    /// `None` when nothing maps the product yet. Filled from
    /// [`crate::service_category`] at write time when a source leaves it
    /// unset.
    pub service_category: Option<String>,
    /// FOCUS `ServiceSubcategory`, under the same rule.
    pub service_subcategory: Option<String>,
    /// The vendor's own product code (`ecs`, `ark`, AWS's `x_ServiceCode`),
    /// which is what a category mapping keys on. `x_` because FOCUS has no
    /// such column.
    pub x_service_code: Option<String>,
    /// The model a model-provider row bills, as the vendor names it. FOCUS
    /// has no model column either.
    pub x_model: Option<String>,
    pub resource_id: Option<String>,
    pub resource_name: Option<String>,
    pub region_id: Option<String>,
    pub billed_cost: Option<f64>,
    pub effective_cost: Option<f64>,
    pub list_cost: Option<f64>,
    pub pricing_quantity: Option<f64>,
    pub pricing_unit: Option<String>,
    /// JSON object text, or `None` when the source reports no tags.
    pub tags: Option<String>,
    /// FOCUS `ConsumedQuantity`: the raw count, before the pricing unit
    /// groups it. Filled for token rows by [`crate::token_meter::fill`].
    pub consumed_quantity: Option<f64>,
    /// FOCUS `ConsumedUnit`; `"Tokens"` for a token count.
    pub consumed_unit: Option<String>,
    /// FOCUS `SkuMeter`: what the provider calls the metered thing.
    pub sku_meter: Option<String>,
    /// FOCUS `SkuPriceDetails`, JSON object text. Token rows carry the
    /// FOCUS 1.5 model and token properties in it; see
    /// [`crate::token_meter`].
    pub sku_price_details: Option<String>,
    /// FOCUS `PrincipalId`: the user or service account the charge was
    /// incurred by. See [`crate::requester`].
    pub principal_id: Option<String>,
    /// FOCUS `CredentialId`: the published id of the API key or session
    /// that authenticated the request, never the secret.
    pub credential_id: Option<String>,
    /// FOCUS `RequesterDetails`, JSON array text describing the two.
    pub requester_details: Option<String>,
}

impl Charge {
    /// An authoritative usage charge with everything optional left unset.
    /// Fill the rest in with struct update syntax.
    pub fn new(
        charge_period_start: DateTime<Utc>,
        charge_period_end: DateTime<Utc>,
        billing_currency: impl Into<String>,
    ) -> Self {
        Self {
            charge_period_start,
            charge_period_end,
            charge_category: ChargeCategory::Usage,
            cost_basis: CostBasis::Authoritative,
            billing_currency: billing_currency.into(),
            billing_account_id: None,
            sub_account_id: None,
            sub_account_name: None,
            charge_description: None,
            service_name: None,
            service_category: None,
            service_subcategory: None,
            x_service_code: None,
            x_model: None,
            resource_id: None,
            resource_name: None,
            region_id: None,
            billed_cost: None,
            effective_cost: None,
            list_cost: None,
            pricing_quantity: None,
            pricing_unit: None,
            tags: None,
            consumed_quantity: None,
            consumed_unit: None,
            sku_meter: None,
            sku_price_details: None,
            principal_id: None,
            credential_id: None,
            requester_details: None,
        }
    }
}

/// One charge of a period, with its identity and the rate it converted to
/// the reporting currency at. `fx_rate` is `None` when no rate covered it.
#[derive(Debug, Clone)]
pub struct SnapshotLine {
    pub charge_id: String,
    pub charge: Charge,
    pub fx_rate: Option<f64>,
}

/// One billing currency and charge category of a frozen month. Amounts are in
/// `currency`, except `billed_cost_base`, which is in the snapshot's reporting
/// currency at the rates of the freeze.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotTotal {
    pub currency: String,
    pub category: String,
    pub billed_cost: f64,
    pub effective_cost: f64,
    pub billed_cost_base: f64,
    pub rows: u64,
    /// Rows with no amount, which are in no sum above.
    pub rows_without_amount: u64,
    /// Rows with an amount but no rate, which are not in `billed_cost_base`.
    pub rows_unconverted: u64,
}

/// A rate a frozen month converted at. `rate: None` counts the rows no rate
/// covered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapshotRate {
    pub currency: String,
    pub rate: Option<f64>,
    pub rows: u64,
}

/// An immutable copy of one period's bill, with where it came from.
#[derive(Debug, Clone)]
pub struct BillingSnapshot {
    pub snapshot_id: String,
    pub key: PeriodKey,
    /// 1 for the first freeze of a period; a later freeze adds one.
    pub revision: u32,
    pub frozen_at: DateTime<Utc>,
    pub batch_id: Option<String>,
    pub channel: Channel,
    pub source_ref: Option<String>,
    pub batch_completed_at: Option<DateTime<Utc>>,
    pub row_count: u64,
    pub checksum: String,
    pub reporting_currency: String,
    /// The month had not ended when it was frozen.
    pub period_open: bool,
    pub totals: Vec<SnapshotTotal>,
    pub rates: Vec<SnapshotRate>,
}

/// What asking to freeze a period did.
#[derive(Debug, Clone)]
pub enum FreezeOutcome {
    /// A new revision was stored.
    Frozen(BillingSnapshot),
    /// The newest revision already holds exactly this bill.
    Unchanged(BillingSnapshot),
    /// The ledger has no rows for the period, so nothing was stored.
    Empty,
}

/// One currency's billed total on both sides of a comparison. `None` means no
/// row on that side carries an amount.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrencyDelta {
    pub currency: String,
    pub frozen: Option<f64>,
    pub current: Option<f64>,
    pub delta: f64,
}

/// What moved within one service or category, in one currency.
#[derive(Debug, Clone, PartialEq)]
pub struct AmountDelta {
    pub label: String,
    pub currency: String,
    pub frozen: f64,
    pub current: f64,
    pub delta: f64,
}

/// How an invoice reached the evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceSource {
    Manual,
    Csv,
}

impl InvoiceSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Csv => "csv",
        }
    }

    /// The source a stored value names.
    pub fn from_stored(value: &str) -> Option<Self> {
        match value {
            "manual" => Some(Self::Manual),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }
}

/// A provider's final bill for a period, as the user recorded it. Evidence to
/// compare the ledger with, never a charge. The breakdown is what the invoice
/// states and is not added to `amount`, which is its final total.
#[derive(Debug, Clone, PartialEq)]
pub struct Invoice {
    pub invoice_id: String,
    pub key: PeriodKey,
    /// The provider's own reference for the invoice.
    pub invoice_ref: String,
    pub currency: String,
    pub amount: f64,
    pub tax: Option<f64>,
    /// Zero or negative.
    pub credits: Option<f64>,
    pub adjustments: Option<f64>,
    /// Narrows the comparison to one billing account's charges.
    pub billing_account_id: Option<String>,
    pub source: InvoiceSource,
    pub source_file: Option<String>,
    pub entered_at: DateTime<Utc>,
}

/// What comparing an invoice with the ledger found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcileStatus {
    Matched,
    Difference,
    /// The figures cannot be compared, whatever they say.
    CannotVerify,
    /// The month has charges and no invoice to compare them with.
    MissingEvidence,
}

/// Why a comparison came out as it did, or what it leaves out.
#[derive(Debug, Clone, PartialEq)]
pub enum ReconcileReason {
    NoLedgerRows,
    /// The scope has charges, none in the invoice's currency.
    CurrencyMismatch,
    /// Every row in the currency is usage with no amount.
    NoAmounts,
    PeriodOpen,
    /// Rows with a derived or estimated amount, which are not in the figure.
    NonAuthoritative {
        rows: usize,
    },
    MixedBillingAccounts {
        accounts: usize,
    },
    PartialCoverage {
        from: Option<NaiveDate>,
        through: Option<NaiveDate>,
    },
    TaxDiffers,
    CreditsDiffer,
    AdjustmentsDiffer,
    /// The invoice's total fits this other month's ledger.
    MonthMismatch {
        period: String,
    },
    /// Usage rows with no amount, beside a bill that has them.
    UsageWithoutAmount {
        rows: usize,
    },
    /// Rows in a currency this invoice does not answer for.
    OtherCurrency {
        currency: String,
        rows: usize,
    },
}

/// One charge category of a comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct ReconcileComponent {
    pub category: ChargeCategory,
    /// What the invoice states, if it breaks this category out.
    pub invoice: Option<f64>,
    pub ledger: f64,
    pub rows: usize,
}

/// What the ledger side of a comparison covers.
#[derive(Debug, Clone, PartialEq)]
pub struct ReconcileCoverage {
    pub rows: usize,
    pub authoritative_rows: usize,
    pub from: Option<NaiveDate>,
    pub through: Option<NaiveDate>,
}

/// One group of invoices held against a set of charges.
#[derive(Debug, Clone, PartialEq)]
pub struct Reconciliation {
    pub status: ReconcileStatus,
    pub currency: String,
    pub invoice_total: f64,
    /// `None` when no row carries an authoritative amount.
    pub ledger_total: Option<f64>,
    /// Invoice minus ledger, in `currency`.
    pub difference: Option<f64>,
    pub tolerance: f64,
    pub components: Vec<ReconcileComponent>,
    pub reasons: Vec<ReconcileReason>,
    pub coverage: ReconcileCoverage,
}

/// How one charge differs between a frozen month and the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChangeKind {
    New,
    Removed,
    Changed,
}

/// One charge that differs, with enough of it to find it in the source bill.
#[derive(Debug, Clone, PartialEq)]
pub struct LineChange {
    pub kind: LineChangeKind,
    /// The group this charge counts under in `by_service` and `by_category`.
    pub service: String,
    pub category: String,
    pub currency: String,
    pub description: Option<String>,
    pub resource_id: Option<String>,
    pub region_id: Option<String>,
    pub charge_period_start: DateTime<Utc>,
    pub frozen: Option<f64>,
    pub current: Option<f64>,
    /// The FOCUS columns that differ on a changed charge, amounts included.
    pub fields: Vec<&'static str>,
}

impl LineChange {
    pub fn delta(&self) -> f64 {
        self.current.unwrap_or(0.0) - self.frozen.unwrap_or(0.0)
    }
}

/// How a frozen month differs from the ledger's current one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnapshotComparison {
    pub new_lines: usize,
    pub removed_lines: usize,
    pub changed_lines: usize,
    pub unchanged_lines: usize,
    pub by_currency: Vec<CurrencyDelta>,
    pub by_service: Vec<AmountDelta>,
    pub by_category: Vec<AmountDelta>,
    /// Every charge that differs, largest move first.
    pub changes: Vec<LineChange>,
}

impl SnapshotComparison {
    pub fn is_identical(&self) -> bool {
        self.new_lines == 0 && self.removed_lines == 0 && self.changed_lines == 0
    }
}

/// A point-in-time balance for a source that reports state rather than
/// charges.
#[derive(Debug, Clone)]
pub struct BalanceSnapshot {
    pub provider: String,
    pub account_id: String,
    pub observed_at: DateTime<Utc>,
    pub balance: f64,
    pub granted_balance: Option<f64>,
    pub topped_up_balance: Option<f64>,
    pub currency: String,
}

/// A calendar month of billing, the unit providers issue a bill in and the
/// unit the ledger replaces as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillingPeriod {
    pub year: i32,
    pub month: u32,
}

impl BillingPeriod {
    pub fn new(year: i32, month: u32) -> Self {
        Self { year, month }
    }

    /// The period the given instant falls in.
    pub fn containing(instant: DateTime<Utc>) -> Self {
        Self::new(instant.year(), instant.month())
    }

    /// The period before this one.
    pub fn previous(&self) -> Self {
        if self.month == 1 {
            Self::new(self.year - 1, 12)
        } else {
            Self::new(self.year, self.month - 1)
        }
    }

    /// `YYYY-MM`, as stored in `billing_period` and in the raw path.
    pub fn label(&self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    /// First day of the period.
    pub fn start(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).expect("a valid billing period")
    }

    /// First day of the following period. Cost Explorer and the BSS API
    /// both take an exclusive end.
    pub fn end_exclusive(&self) -> NaiveDate {
        let (year, month) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        NaiveDate::from_ymd_opt(year, month, 1).expect("a valid billing period")
    }
}

/// Identifier of a billing source.
///
/// Persisted verbatim in the `cloud_accounts` table, so these strings are
/// part of the on-disk format and must not be renamed without a migration.
///
/// [`SourceId::descriptor`] resolves against whichever source registry the
/// target compiled — see `cloud::registry` — so it is implemented there
/// rather than here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SourceId(String);

impl SourceId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for SourceId {
    fn from(id: &str) -> Self {
        Self(id.to_string())
    }
}

impl From<String> for SourceId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// What a source reports, and therefore what there is to refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reporting {
    /// Cost accrued over a period. Refreshing means re-fetching the current
    /// billing period and, for a while after it ends, the one before it.
    Periodic,
    /// A point-in-time balance. There is no period cost and no history to
    /// backfill, so a refresh reads the balance as it stands.
    Snapshot,
}

/// Cloud account information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudAccount {
    /// Account ID
    pub id: String,
    /// Account name (user-defined)
    pub name: String,
    /// Billing source this account belongs to; see `cloud::registry`.
    pub source_id: SourceId,
    /// Region (optional)
    pub region: Option<String>,
    /// Created time
    pub created_at: DateTime<Utc>,
    /// Last synced time
    pub last_synced_at: Option<DateTime<Utc>>,
    /// Is enabled
    pub enabled: bool,
    /// The first characters of the access key, kept in the database so a
    /// list of accounts can be shown without reading the keyring — see
    /// [`access_key_hint`]. `None` for an account stored before the hint
    /// was recorded.
    pub access_key_hint: Option<String>,
    /// Where the provider's billing export lands (`s3://bucket/prefix` for
    /// an AWS Data Exports-backed account). `None` for an account read by
    /// its billing API, and for one stored before exports were supported.
    pub export_uri: Option<String>,
    /// Read the credentials from this machine — the environment, or the
    /// provider's credentials file — each time they are needed, and keep
    /// none in the keyring.
    pub system_credentials: bool,
    /// Allow guarded write actions (e.g. EC2 stop/start) on this account.
    /// Off by default so production accounts stay strictly read-only even
    /// when global cloud actions are opted in.
    #[serde(default)]
    pub allow_actions: bool,
}

/// How much of an access key is kept as a hint.
const HINT_CHARS: usize = 8;

/// The part of an access key worth keeping in the clear: enough to tell two
/// accounts apart in a list, never enough to authenticate with.
///
/// The secret half is never hinted at, at any length.
pub fn access_key_hint(access_key: &str) -> String {
    access_key.chars().take(HINT_CHARS).collect()
}

impl CloudAccount {
    /// The access key as the UI shows it, or `None` for an account whose
    /// hint was never recorded.
    ///
    /// Reading the key itself would mean a keyring prompt, which is not
    /// something a list of accounts should cost; see
    /// [`crate::db::account_context`].
    pub fn masked_access_key(&self) -> Option<String> {
        self.access_key_hint
            .as_ref()
            .map(|hint| format!("{}****", hint))
    }
}

/// Budget information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetInfo {
    /// Account ID
    pub account_id: String,
    /// Monthly budget amount
    pub monthly_budget: f64,
    /// Currency
    pub currency: String,
    /// Alert threshold (percentage, e.g., 80.0 for 80%)
    pub alert_threshold: f64,
    /// Created time
    pub created_at: DateTime<Utc>,
    /// Updated time
    pub updated_at: DateTime<Utc>,
}

/// Budget status (comparison of budget vs actual)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetStatus {
    /// Account ID
    pub account_id: String,
    /// Account name
    pub account_name: String,
    /// Monthly budget
    pub monthly_budget: f64,
    /// The percent of the budget that alerts, as saved.
    pub alert_threshold: f64,
    /// Current month actual cost
    pub current_cost: f64,
    /// Currency
    pub currency: String,
    /// Percentage used (0-100+)
    pub percentage_used: f64,
    /// Remaining budget (can be negative if over budget)
    pub remaining: f64,
    /// Whether alert threshold is exceeded
    pub alert_triggered: bool,
}

/// The most recent balance a source reported for an account.
#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    pub balance: f64,
    pub granted_balance: Option<f64>,
    pub topped_up_balance: Option<f64>,
    /// The currency the source reports in, which is not converted: a
    /// balance is what is left in an account, not an amount spent.
    pub currency: String,
    pub observed_at: DateTime<Utc>,
}

/// One day's charges, as `(YYYY-MM-DD, amount)` in the reporting currency.
pub type DailyTotal = (String, f64);

/// One service's charges on one day, in the reporting currency.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceDailyTotal {
    pub provider: String,
    /// `coalesce(service_name, 'Other')`, as everywhere a service is grouped.
    pub service: String,
    /// `YYYY-MM-DD`.
    pub day: String,
    pub amount: f64,
}

/// Untagged Usage charges of a period rolled up to one `(provider,
/// service)` row — what the Unallocated explainer card lists.
#[derive(Debug, Clone, PartialEq)]
pub struct UntaggedServiceUsage {
    pub provider: String,
    pub service: Option<String>,
    /// In the reporting currency.
    pub amount: f64,
}

/// The run-rate forecast for a billing period: what the month costs at the
/// pace seen so far (the OptScale run-rate model).
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodForecast {
    /// Charged so far this period, in the reporting currency.
    pub month_to_date: f64,
    /// `month_to_date` spread over the days since the baseline.
    pub daily_rate: f64,
    /// `month_to_date + daily_rate * days remaining`. A past period
    /// forecasts its own total; a period with no charges yet forecasts 0.
    pub forecast: f64,
    pub days_elapsed: i64,
    pub days_in_month: i64,
}

/// A billing period against the one before it, from a single pass over the
/// ledger — the OptScale pattern of querying one window covering both
/// periods and splitting each bucket by which side it falls on.
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodOverPeriod {
    /// Net totals across every charge category, as in
    /// [`crate::ledger::query::total_for_period`].
    pub current_total: f64,
    pub previous_total: f64,
    /// `(service, amount)` across providers, largest first; a net-negative
    /// service is dropped, as in `provider_service_totals`.
    pub current_by_service: Vec<(String, f64)>,
    pub previous_by_service: Vec<(String, f64)>,
}

/// How much of a period-over-period delta one charge category explains.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryDelta {
    pub category: String,
    pub current: f64,
    pub previous: f64,
    pub delta: f64,
}

/// The direction one service moved between two periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementKind {
    /// No charges in the previous period, some in the current.
    Appeared,
    /// Charges in the previous period, none in the current.
    Vanished,
    Grown,
    Shrunk,
}

/// How much of a period-over-period delta one service explains.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceMovement {
    /// `coalesce(service_name, 'Other')`, as everywhere a service is grouped.
    pub service: String,
    pub kind: MovementKind,
    pub current: f64,
    pub previous: f64,
    pub delta: f64,
}

/// A period's change against the one before it, decomposed two ways, with
/// the reconciliation check Wealthfolio applies to its attribution: the
/// components must add back up to the total they claim to explain.
#[derive(Debug, Clone, PartialEq)]
pub struct CostChangeDecomposition {
    pub billing_period: String,
    pub previous_period: String,
    pub current_total: f64,
    pub previous_total: f64,
    /// `current_total - previous_total`: the number being explained.
    pub total_delta: f64,
    /// The delta split by charge category, largest absolute first — the
    /// partition `residual` is measured against.
    pub by_category: Vec<CategoryDelta>,
    /// The same delta split by service, largest absolute first — a second,
    /// independent partition, for the "what grew" view.
    pub by_service: Vec<ServiceMovement>,
    /// `total_delta` minus what `by_category` explains. On data written by
    /// one code path this is floating-point noise; a real gap means money
    /// in a bucket the decomposition does not know about.
    pub residual: f64,
    /// `|residual|` within the tolerance of `reconcile`.
    pub reconciled: bool,
}

/// The run-rate forecast with a band around it, derived from the spread of
/// the daily costs seen so far — the simplified version of Wealthfolio's
/// Monte-Carlo percentile bands: one standard deviation each way instead of
/// simulated paths.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastBands {
    /// Charged so far this period, in the reporting currency.
    pub month_to_date: f64,
    /// The point forecast, as [`crate::ledger::query::forecast_for_period`]
    /// computes it.
    pub expected: f64,
    /// `month_to_date + (daily_mean + daily_stddev) * remaining days`.
    pub optimistic: f64,
    /// `month_to_date + max(daily_mean - daily_stddev, 0) * remaining days`.
    pub pessimistic: f64,
    /// Mean daily cost over the days since the baseline — the same value as
    /// [`PeriodForecast::daily_rate`].
    pub daily_mean: f64,
    /// Sample standard deviation of the daily costs; 0 with fewer than two
    /// days of data.
    pub daily_stddev: f64,
}

/// Which part of an LLM bill a token row belongs to, by its FOCUS 1.5
/// `TokenDirection` and `TokenCacheAction`. See
/// [`crate::token_meter::class_of`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenClass {
    /// Input served from no cache, or whose cache interaction the bill
    /// does not say.
    Input,
    Output,
    /// Input served from a prompt cache: `TokenCacheAction` "Read".
    CacheRead,
    /// Input placed into a prompt cache: `TokenCacheAction` "Write".
    CacheWrite,
    /// Tokens with no `TokenDirection`: a meter that counts input and
    /// output together, as Model Studio's and Ark's bills do.
    Unsplit,
}

/// One model's token economics for a billing period, against the one before
/// it — the row the Models page is built from.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelTokenSummary {
    pub provider: String,
    /// The model name, as the import wrote it into `x_model`.
    pub model: String,
    /// In the reporting currency.
    pub usage_cost: f64,
    /// The previous period's spend, in the reporting currency.
    pub previous_cost: f64,
    /// Input that touched no cache, as [`TokenClass::Input`].
    pub tokens_in: f64,
    pub tokens_out: f64,
    /// Input served from a prompt cache.
    pub tokens_cache_read: f64,
    /// Input placed into a prompt cache.
    pub tokens_cache_write: f64,
    /// Tokens the bill does not split into input and output.
    pub tokens_unsplit: f64,
    /// The previous period's tokens, all classes together — what its
    /// `previous_cost` bought, so the two periods' unit costs compare.
    pub previous_tokens: f64,
    /// `false` for a model whose rows carry cost but no token-metered
    /// pricing quantities — unit economics cannot be computed for it.
    pub has_token_data: bool,
}

impl ModelTokenSummary {
    /// Every token of the period, each counted once.
    pub fn tokens(&self) -> f64 {
        self.tokens_in
            + self.tokens_out
            + self.tokens_cache_read
            + self.tokens_cache_write
            + self.tokens_unsplit
    }

    /// Input tokens the bill tells apart from output, cache reads and
    /// writes included: what a cache-read share is a share of.
    pub fn input_side(&self) -> f64 {
        self.tokens_in + self.tokens_cache_read + self.tokens_cache_write
    }
}

/// One model's tokens on one day, as the Models page's daily series plots it.
#[derive(Debug, Clone, PartialEq)]
pub struct DailyModelTokens {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub model: String,
    pub tokens: f64,
}

/// How loudly a token-economics finding should be presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingSeverity {
    Info,
    Notice,
    Warning,
}

/// One observation about the period's model spend — the same pattern as
/// [`DataQualityIssue`], for the Models page.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenFinding {
    pub title: String,
    /// User-readable, with the numbers in it.
    pub detail: String,
    pub severity: FindingSeverity,
}

/// How bad a data-quality issue is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSeverity {
    Info,
    Warning,
    Critical,
}

/// Which check raised an issue — stable identifiers the UI can key on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataQualityKind {
    /// Charges no FX rate covers: missing from every converted total.
    UnconvertedCharges,
    /// Usage carrying no value for the tag the attribution page groups by.
    UntaggedUsage,
    /// Usage of a service that carries no region.
    MissingRegion,
    /// `cloud::deduction`'s escape hatch: a bill line whose named
    /// deductions did not add up.
    UnreconciledAdjustment,
    /// Usage of a product no FOCUS service-category mapping knows yet.
    UncategorizedUsage,
}

impl DataQualityKind {
    /// Stable snake_case identifier. Stored in the app-state database as
    /// part of a dismissal key, so these strings are part of the on-disk
    /// format.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnconvertedCharges => "unconverted_charges",
            Self::UntaggedUsage => "untagged_usage",
            Self::MissingRegion => "missing_region",
            Self::UnreconciledAdjustment => "unreconciled_adjustment",
            Self::UncategorizedUsage => "uncategorized_usage",
        }
    }
}

/// One finding of the ledger's health check — the Wealthfolio Health
/// Center pattern: the warnings attach to the period every metric is read
/// from, rather than living in a separate report nobody opens.
#[derive(Debug, Clone, PartialEq)]
pub struct DataQualityIssue {
    pub kind: DataQualityKind,
    pub severity: IssueSeverity,
    /// User-readable, with the numbers in it.
    pub message: String,
    /// Reporting-currency amount behind the issue; `None` for unconverted
    /// charges, whose amounts are in currencies that cannot be summed.
    pub affected_amount: Option<f64>,
    pub affected_count: i64,
}

impl DataQualityIssue {
    /// The key a dismissal is stored under: `{kind}:{billing_period}`.
    /// Amounts and counts are deliberately not in it — an issue dismissed
    /// for a period stays dismissed however its numbers move, and a kind
    /// emitted per service (MissingRegion) dismisses as one finding for
    /// the period.
    pub fn dismissal_key(&self, billing_period: &str) -> String {
        format!("{}:{}", self.kind.as_str(), billing_period)
    }
}

/// A stored dimension of `fct_charge` to break a period down by. Region
/// and service category are ingested with every charge but were never
/// grouped on until now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakdownDim {
    /// `coalesce(service_name, 'Other')`, as everywhere a service is grouped.
    Service,
    Region,
    ServiceCategory,
    /// A resource's id; its name is display metadata, never its identity.
    /// A charge with no resource reads as `'Other'`. Only a second level — the
    /// Attribution treemap's resources inside a service.
    Resource,
}

/// One signed child of a breakdown bucket. Resource children are keyed by
/// id (`None` for unresourced charges), with names kept only for display.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakdownPart {
    pub outer: String,
    pub inner: Option<String>,
    pub resource_name: Option<String>,
    pub amount: f64,
}

/// One of a period's costliest resources.
#[derive(Debug, Clone, PartialEq)]
pub struct TopResource {
    pub resource_id: String,
    /// `any_value` of the group: name and service are stable per resource
    /// id, so grouping by id alone does not split a resource whose display
    /// name the provider reissued.
    pub resource_name: Option<String>,
    pub service: String,
    /// In the reporting currency.
    pub amount: f64,
}

/// An account as the ledger knows it: whatever it holds under one
/// `(provider, account_id)`, whether or not an account row still names it.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgerAccount {
    pub provider: String,
    pub account_id: String,
    /// `YYYY-MM` of the first and last period with charges; `None` for an
    /// account that holds only balance snapshots.
    pub first_period: Option<String>,
    pub last_period: Option<String>,
    pub charges: i64,
    /// Usage in the reporting currency, across every period.
    pub usage_cost: f64,
}

/// The regions AWS enables for every account. Opt-in regions are left out:
/// scanning one the account has not enabled only fails.
pub const AWS_DEFAULT_REGIONS: &[&str] = &[
    "us-east-1",
    "us-east-2",
    "us-west-1",
    "us-west-2",
    "ca-central-1",
    "sa-east-1",
    "eu-west-1",
    "eu-west-2",
    "eu-west-3",
    "eu-central-1",
    "eu-north-1",
    "ap-south-1",
    "ap-northeast-1",
    "ap-northeast-2",
    "ap-northeast-3",
    "ap-southeast-1",
    "ap-southeast-2",
];

/// A resource as an inventory scan saw it: corkscrew's `resource_observations`,
/// one row per resource, copied into the ledger by an inventory import.
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryResource {
    /// The ledger's source id the resource belongs to, e.g. `AWS`.
    pub provider: String,
    /// The provider-side account (the 12-digit AWS account id), when the
    /// scan names it.
    pub cloud_account_id: Option<String>,
    /// The scan's own id for the resource: an ARN, or a Cloud Control
    /// identifier when no ARN was found.
    pub resource_id: String,
    pub arn: Option<String>,
    /// The scanner's type, e.g. `ec2:instance` or `AWS::EC2::Instance`.
    pub resource_type: String,
    pub region: Option<String>,
    pub name: Option<String>,
    /// JSON object text; `None` when the scan reported no tags.
    pub tags: Option<String>,
    /// The configuration a describe returned, as JSON object text; `None`
    /// when the scan found the resource but could not describe it.
    pub properties: Option<String>,
    /// When the provider says the resource was created, and last changed.
    /// `None` when the provider does not say, or the scan predates
    /// corkscrew recording it.
    pub created_at: Option<DateTime<Utc>>,
    pub modified_at: Option<DateTime<Utc>>,
}

/// What the current inventory covers: the one scan it was imported from.
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryScope {
    pub scan_id: String,
    pub scanned_at: DateTime<Utc>,
    pub imported_at: DateTime<Utc>,
    pub source_path: String,
    /// The regions the scan was asked for. A resource the bill names in
    /// another region was never looked for, so is not "missing".
    pub regions: Vec<String>,
    pub resource_count: i64,
    /// Which enrichment plugin wrote the inventory, and at what version —
    /// `corkscrew cloudbridge-r5`, or `demo`. `None` for a scan imported
    /// before the ledger recorded it. The ledger reads only the two tables,
    /// so this is what tells one scanner's inventory from another's.
    pub scanner: Option<String>,
    /// Whether every part of the scan was observed. A partial scan listed
    /// what it could but reported errors for some service or type (a
    /// describe that failed, a page it did not get), so a billed resource
    /// it does not have may only be one it did not reach.
    pub complete: bool,
}

/// One resource's usage cost in a billing period, as the bill names it.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceCost {
    pub provider: String,
    /// The provider-side account the charges were incurred in, when the
    /// bill says (`sub_account_id`, else `billing_account_id`).
    pub cloud_account_id: Option<String>,
    pub resource_id: String,
    pub resource_name: Option<String>,
    pub service: String,
    pub region: Option<String>,
    /// In the reporting currency.
    pub usage_cost: f64,
    /// Whether any of the charges is for an idle public IPv4 address: AWS
    /// bills an address that is allocated but not attached to anything.
    pub idle_public_ip: bool,
    /// NAT Gateway hours the bill charges for this resource: the fixed
    /// part of a NAT Gateway's price, paid whether traffic flows or not.
    pub nat_gateway_hours: f64,
    /// Gigabytes the bill says this resource processed as a NAT Gateway.
    pub nat_gateway_gb: f64,
}

/// One kind of charge on one resource in a period: the bill's description
/// line, how much of it and what it cost. What a script rule reads to tell
/// an hour charge from a traffic charge.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceChargeLine {
    pub provider: String,
    pub resource_id: String,
    pub description: Option<String>,
    /// `consumed_unit`, else `pricing_unit`.
    pub unit: Option<String>,
    /// `consumed_quantity`, else `pricing_quantity`; 0 when the bill has
    /// neither.
    pub quantity: f64,
    /// Usage cost in the reporting currency.
    pub cost: f64,
}

/// How much of one service a resource used in a period, in the bill's
/// own unit: what a split bill says per resource when the free allowance
/// leaves nothing to price.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceUsage {
    pub provider: String,
    pub resource_id: String,
    pub service: String,
    pub unit: Option<String>,
    pub quantity: f64,
}

/// What an Insights finding says about a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsightKind {
    /// An instance the scan saw stopped: no compute charge, but its
    /// volumes and addresses still bill.
    StoppedInstance,
    /// A public IPv4 address the bill charges as idle.
    IdlePublicIp,
    /// A NAT Gateway the bill charges hours for while it processed next to
    /// no traffic.
    IdleNatGateway,
    /// A resource with no owner tag and no stack or app that manages it.
    Unclaimed,
    /// A finding from a script rule: the index of the rule in
    /// [`ScriptRun::rules`]. Desktop only; the browser runs only the
    /// built-in kinds.
    Script(u16),
    /// A resource the bill charges for that the inventory does not have,
    /// in a region the scan covered.
    NotInInventory,
}

/// A script rule as the Insights page names it. `id` is the file's stem.
#[derive(Debug, Clone, PartialEq)]
pub struct InsightRuleInfo {
    pub id: String,
    /// The stat card's label, upper case by convention.
    pub label: String,
    pub title: String,
    pub explanation: String,
}

/// A script rule that could not run, or returned something unusable.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptError {
    /// The file, by name.
    pub file: String,
    pub message: String,
}

/// What the script rules made of one period.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScriptRun {
    /// Where the rules are read from; `None` where there are none to read
    /// (the browser).
    pub dir: Option<String>,
    /// The rules that loaded, in file-name order; a finding's
    /// [`InsightKind::Script`] indexes into this.
    pub rules: Vec<InsightRuleInfo>,
    pub findings: Vec<InsightFinding>,
    pub errors: Vec<ScriptError>,
}

/// One resource worth a look, and what it costs.
#[derive(Debug, Clone, PartialEq)]
pub struct InsightFinding {
    pub kind: InsightKind,
    pub provider: String,
    pub cloud_account_id: Option<String>,
    pub resource_id: String,
    pub name: Option<String>,
    /// The scanner's type for inventory findings, the bill's service name
    /// for bill-only ones.
    pub resource_kind: String,
    pub region: Option<String>,
    /// This period's usage cost in the reporting currency; 0 when the bill
    /// names no charge for the resource.
    pub cost: f64,
    /// What the finding rests on, in a sentence.
    pub evidence: String,
}

/// The Insights page's model: findings worst-cost first, and how much of
/// the inventory could be judged at all.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InsightsReport {
    pub findings: Vec<InsightFinding>,
    pub resources: usize,
    /// Resources a describe returned configuration for. State-based
    /// findings (stopped instances) can only judge these.
    pub described: usize,
    /// Unclaimed resources the bill charges nothing for this period:
    /// counted, not listed, so they do not bury the ones that cost.
    pub unclaimed_free: usize,
    /// Whether the period's bill names the resources the findings are
    /// about — those of a judged source (AWS) — at all. Without that, a
    /// finding has no price, and unclaimed resources are listed whatever
    /// they cost rather than only when they cost something. Another
    /// source's resource-level rows (a split Cloudflare bill) do not price
    /// AWS's findings.
    pub priced: bool,
    /// What the bill charges each inventory resource this period, by its
    /// index in the resources the report was built from; 0 for one the
    /// bill does not name.
    pub resource_cost: Vec<f64>,
    /// Of the bill's resource-level usage cost, how much matched an
    /// inventory resource.
    pub matched_cost: f64,
    pub billed_cost: f64,
}

/// One `(provider, service, tag_value)` usage bucket of a period.
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceTagUsage {
    pub provider: String,
    /// `coalesce(service_name, 'Other')`, as everywhere a service is grouped.
    pub service: String,
    /// `'Unallocated'` for a charge with no value for the tag key, as in
    /// [`crate::ledger::query::tag_usage_breakdown`].
    pub tag_value: String,
    /// In the reporting currency.
    pub amount: f64,
}

/// The result of an ad-hoc query, with every value already rendered as
/// text — the query page shows it without touching duckdb types.
#[derive(Debug, Clone, PartialEq)]
pub struct AdhocResult {
    pub columns: Vec<String>,
    /// Per column: whether to right-align, decided by the first non-NULL
    /// value seen — a column of nothing but NULLs left-aligns.
    pub numeric: Vec<bool>,
    /// A NULL stays `None`, so the UI can grey it rather than print "NULL".
    pub rows: Vec<Vec<Option<String>>>,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

// ==================== Cloud resource actions ====================

/// Power management operation on an AWS EC2 instance.
///
/// Only Stop and Start exist — never Terminate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ec2PowerAction {
    Stop,
    Start,
}

impl Ec2PowerAction {
    /// Stored identifier for the audit log.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "ec2:stop",
            Self::Start => "ec2:start",
        }
    }
}

/// How risky an action target is, evaluated from live AWS metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionRiskLevel {
    /// Advisory note; action can proceed.
    Warning,
    /// Hard block: CloudBridge refuses to execute the action (e.g., Spot
    /// instance or instance-store root volume where stop is unsupported or
    /// causes data loss).
    Blocked,
}

/// One guardrail finding raised during pre-flight inspection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionRisk {
    pub level: ActionRiskLevel,
    /// Stable identifier (e.g. `"spot"`, `"instance_store"`, `"asg"`, `"eks"`, `"prod_tag"`).
    pub code: &'static str,
    /// Human-readable explanation shown in the confirmation dialog.
    pub message: String,
}

/// Live pre-flight check before executing an EC2 Stop or Start action.
#[derive(Debug, Clone)]
pub struct Ec2Preflight {
    /// CloudBridge account id whose credentials passed pre-flight.
    pub account_id: String,
    pub account_name: String,
    pub region: String,
    pub instance_id: String,
    pub instance_name: Option<String>,
    pub instance_type: Option<String>,
    /// Live EC2 state from `DescribeInstances`.
    pub live_state: String,
    pub action: Ec2PowerAction,
    /// Whether AWS `DryRun=true` confirmed IAM permission for this action.
    pub dry_run_ok: bool,
    pub dry_run_error: Option<String>,
    pub risks: Vec<ActionRisk>,
}

impl Ec2Preflight {
    /// Whether the action is permitted to execute (no hard blocks and DryRun passed).
    pub fn can_execute(&self) -> bool {
        self.dry_run_ok
            && !self
                .risks
                .iter()
                .any(|r| r.level == ActionRiskLevel::Blocked)
    }

    /// Stopping an instance is always guarded by typing the exact instance id.
    pub fn requires_typed_confirmation(&self) -> bool {
        self.action == Ec2PowerAction::Stop
    }
}

/// Result of executing an EC2 power action.
#[derive(Debug, Clone)]
pub struct Ec2ActionResult {
    pub instance_id: String,
    pub previous_state: String,
    pub current_state: String,
}

/// One row of `action_audit`: a permanent local record of every cloud action
/// attempted from CloudBridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionAudit {
    pub id: String,
    pub created_at: DateTime<Utc>,
    pub provider: String,
    pub account_id: String,
    pub region: String,
    pub resource_id: String,
    pub action: String,
    pub status: String,
    pub before_state: Option<String>,
    pub after_state: Option<String>,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("a real date")
    }

    #[test]
    fn a_period_is_the_month_an_instant_falls_in() {
        let instant = day(2026, 9, 19)
            .and_hms_opt(12, 0, 0)
            .expect("midday exists")
            .and_utc();

        assert_eq!(
            BillingPeriod::containing(instant),
            BillingPeriod::new(2026, 9)
        );
        assert_eq!(BillingPeriod::new(2026, 9).label(), "2026-09");
    }

    #[test]
    fn a_periods_bounds_are_the_first_of_its_month_and_the_next() {
        let period = BillingPeriod::new(2026, 2);

        assert_eq!(period.start(), day(2026, 2, 1));
        assert_eq!(period.end_exclusive(), day(2026, 3, 1));
    }

    #[test]
    fn december_rolls_over_into_january() {
        let december = BillingPeriod::new(2026, 12);

        assert_eq!(december.end_exclusive(), day(2027, 1, 1));
        assert_eq!(december.previous(), BillingPeriod::new(2026, 11));
        assert_eq!(
            BillingPeriod::new(2026, 1).previous(),
            BillingPeriod::new(2025, 12)
        );
    }

    #[test]
    #[should_panic(expected = "a valid billing period")]
    fn a_period_that_is_not_a_month_has_no_start() {
        let _ = BillingPeriod::new(2026, 13).start();
    }

    #[test]
    #[should_panic(expected = "a valid billing period")]
    fn a_period_that_is_not_a_month_has_no_end() {
        let _ = BillingPeriod::new(2026, 13).end_exclusive();
    }
}
