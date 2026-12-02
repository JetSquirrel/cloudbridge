//! Cloud Account Management View

use chrono::Utc;
use gpui_kit::component::{
    button::*,
    checkbox::Checkbox,
    dialog::{AlertDialog, Cancel, Dialog, DialogButtonProps, DialogFooter},
    input::{Input, InputState},
    scroll::ScrollableElement,
    tooltip::Tooltip,
    *,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::HashSet;
use uuid::Uuid;

use crate::cloud::registry::{self, SourceDescriptor};
use crate::cloud::{BillingPeriod, CloudAccount};
use crate::db;
use crate::ingest;
use crate::ledger::query::{self, DataQualityIssue, DataQualityKind, IssueSeverity};
use crate::ui::theme::CardOutline as _;

use super::data_health::{self, HealthCard};
use super::{data, dialogs, fmt, theme};

/// What the delete dialog is asking about.
#[derive(Debug, Clone, PartialEq)]
enum PendingDelete {
    /// A configured account, by id; its history goes only if the dialog's
    /// checkbox says so.
    Account(String),
    /// The billing history of an account that no longer exists, by id.
    History(String),
}

/// The docs site's provider permissions page; each source's setup hint
/// links to its section.
const POLICIES_URL: &str = "https://cloudbridge.jetsquirrel.cloud/policies.html";

/// What a source's API credential is and what it must be allowed to do,
/// with the anchor of its section on the permissions page. `None` for the
/// sources read from a bill file, whose form explains that instead.
fn setup_hint(source_id: &str) -> Option<(SharedString, &'static str)> {
    match source_id {
        "AWS" => Some((tr!("accounts.hint_aws"), "aws-cost-explorer")),
        "Aliyun" => Some((tr!("accounts.hint_aliyun"), "alibaba-cloud")),
        "Azure" => Some((tr!("accounts.hint_azure"), "azure")),
        "GCP" => Some((tr!("accounts.hint_gcp"), "google-cloud")),
        "Cloudflare" => Some((tr!("accounts.hint_cloudflare"), "cloudflare")),
        "DeepSeek" => Some((tr!("accounts.hint_deepseek"), "deepseek")),
        _ => None,
    }
}

/// Column widths (rem) shared by the accounts table header and its rows,
/// so the two cannot drift apart.
const COLUMN_REMS: [f32; 7] = [10.0, 10.0, 8.0, 7.0, 6.0, 8.0, 12.0];

/// Account Management View
pub struct AccountsView {
    /// Account list
    accounts: Vec<CloudAccount>,
    /// Real table/card data, once the background load has landed.
    accounts_data: Option<data::AccountsData>,
    /// The data-health card's findings; lands in the same flight as
    /// `accounts_data`. `None` until a load completes (or after a health
    /// load failure — the card is advisory, never an error banner — and
    /// after a dismissal, which hides the card until the next load).
    health: Option<AccountsHealth>,
    /// The Data health card lists every finding, not only the worst few.
    health_expanded: bool,
    /// A table/card data load is in flight; reloads do not pile on.
    loading_data: bool,
    /// A save is in flight; the dialog's Save button is disabled.
    saving: bool,
    /// Per-account actions in flight, by account id: the row's button is
    /// disabled and a second click is a no-op.
    validating_ids: HashSet<String>,
    importing_ids: HashSet<String>,
    deleting_ids: HashSet<String>,
    /// Whether to show add dialog
    show_add_dialog: bool,
    /// Another page asked for the add dialog (Overview's empty state); it
    /// opens on the next render, which has the window focus needs.
    open_add_dialog_requested: bool,
    /// The add dialog's own form error, kept apart from the page banner so
    /// neither leaks into the other.
    dialog_error: Option<String>,
    /// What awaits delete confirmation, if anything.
    pending_delete: Option<PendingDelete>,
    /// The delete dialog's "also delete its billing history" choice. Off
    /// each time the dialog opens: removing history is never the default.
    delete_history: bool,
    /// Error message
    error: Option<String>,
    /// Success message
    success: Option<String>,
    /// Neutral in-progress message, shown while an action runs
    info: Option<String>,
    /// Bumped whenever a banner is (re)assigned; an auto-fade timer only
    /// clears the banners while its own generation is still current.
    message_generation: u64,
    /// Bumped on every accounts-list load; stale completions are discarded.
    accounts_generation: u64,
    /// Bumped on every table-data load; stale completions are discarded.
    data_generation: u64,
    /// Input field states
    name_input: Entity<InputState>,
    ak_input: Entity<InputState>,
    sk_input: Entity<InputState>,
    region_input: Entity<InputState>,
    export_uri_input: Entity<InputState>,
    /// Billing source selected in the add dialog
    selected_source: &'static SourceDescriptor,
    /// What the last "Fill from system" click found, if there has been one.
    fill_status: Option<FillStatus>,
    /// The add dialog's "use this machine's credentials" choice: on when
    /// it opens if the machine has a key for the source, so a machine set
    /// up for the CLI needs nothing typed and nothing kept.
    use_system_credentials: bool,
    /// Re-renders the table when the background schedule's status changes,
    /// so a row's refresh failure shows up and clears without a reload.
    /// Taken on the first load: the schedule starts after the stores open.
    #[cfg(not(target_family = "wasm"))]
    refresh_status: Option<Subscription>,
}

/// Where a typed key goes, said where it is typed.
fn keyring_note() -> SharedString {
    if cfg!(target_os = "macos") {
        tr!("accounts.keyring_macos")
    } else if cfg!(target_os = "windows") {
        tr!("accounts.keyring_windows")
    } else {
        tr!("accounts.keyring_other")
    }
}

/// The places credentials are looked for, as one phrase.
fn places_or(source: &SourceDescriptor) -> String {
    let places = source
        .credential_places()
        .join(&rust_i18n::t!("accounts.join_or"));
    if cfg!(target_os = "windows") {
        places.replace("~/", "%USERPROFILE%\\").replace('/', "\\")
    } else {
        places
    }
}

/// Whether this machine has a usable key for `source` right now: a key,
/// and its secret where the source needs one.
fn has_system_credentials(source: &SourceDescriptor) -> bool {
    source
        .credentials_from_system()
        .is_some_and(|found| !source.needs_secret_key() || found.secret_key.is_some())
}

/// The outcome of one attempt to fill the form from this machine.
enum FillStatus {
    /// Filled, from the variable or file named.
    Filled(String),
    /// Nothing found, having looked in the places named.
    NotFound(String),
}

impl AccountsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("accounts.ph_name")));
        let ak_input = cx.new(|cx| InputState::new(window, cx).placeholder("Access Key ID"));
        let sk_input = cx.new(|cx| InputState::new(window, cx).placeholder("Secret Access Key"));
        let region_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr!("accounts.ph_region"))
                .default_value("us-east-1")
        });
        let export_uri_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("accounts.ph_export_uri")));

        let default_source = registry::default_source();

        Self {
            accounts: Vec::new(),
            accounts_data: None,
            health: None,
            health_expanded: false,
            loading_data: false,
            saving: false,
            validating_ids: HashSet::new(),
            importing_ids: HashSet::new(),
            deleting_ids: HashSet::new(),
            show_add_dialog: false,
            open_add_dialog_requested: false,
            dialog_error: None,
            pending_delete: None,
            delete_history: false,
            fill_status: None,
            use_system_credentials: false,
            error: None,
            success: None,
            info: None,
            message_generation: 0,
            accounts_generation: 0,
            data_generation: 0,
            name_input,
            ak_input,
            sk_input,
            region_input,
            export_uri_input,
            selected_source: default_source,
            #[cfg(not(target_family = "wasm"))]
            refresh_status: None,
        }
    }

    /// Watch the background schedule's status, once it exists.
    fn watch_refresh_status(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_family = "wasm"))]
        if self.refresh_status.is_none() {
            if let Some(status) = cx
                .try_global::<crate::background::GlobalStatus>()
                .map(|global| global.0.clone())
            {
                self.refresh_status = Some(cx.observe(&status, |_, _, cx| cx.notify()));
            }
        }
        #[cfg(target_family = "wasm")]
        let _ = cx;
    }

    /// Why the background schedule's last try at this account failed, while
    /// it is still failing. The browser has no schedule.
    fn refresh_failure(&self, account_id: &str, cx: &App) -> Option<String> {
        #[cfg(not(target_family = "wasm"))]
        return cx
            .try_global::<crate::background::GlobalStatus>()
            .and_then(|global| global.0.read(cx).failing.get(account_id).cloned());
        #[cfg(target_family = "wasm")]
        {
            let _ = (account_id, cx);
            None
        }
    }

    /// Start the first load of the table and the configured-accounts list
    /// if none has run. The app shell calls this on the page's first
    /// visit, so construction — and window opening — stays cheap and the
    /// hidden pages do not race the visible one for the ledger at startup.
    pub fn ensure_loaded(&mut self, cx: &mut Context<Self>) {
        self.watch_refresh_status(cx);
        if self.accounts_data.is_none() && !self.loading_data {
            self.load_accounts(cx);
            self.load_data(cx);
        }
    }

    /// Load the configured-accounts list off the UI thread, like load_data
    /// does: the read opens the ledger database, which blocks.
    fn load_accounts(&mut self, cx: &mut Context<Self>) {
        self.accounts_generation += 1;
        let generation = self.accounts_generation;
        cx.spawn(async move |this, cx| {
            let outcome = smol::unblock(db::get_all_accounts)
                .await
                .map_err(|e| e.to_string());

            cx.update(|cx| {
                this.update(cx, |this, cx| {
                    if this.accounts_generation != generation {
                        return;
                    }
                    match outcome {
                        Ok(accounts) => {
                            this.accounts = accounts;
                            this.error = None;
                        }
                        Err(e) => {
                            this.error = Some(tr!("accounts.load_failed", error = e).into());
                        }
                    }
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Reload both the table/card data and the configured-accounts list.
    /// Called by the app shell when this page is navigated to; a no-op for
    /// the table data while a load is already in flight. Existing data
    /// stays on screen while the reload runs — no loading flash.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.watch_refresh_status(cx);
        self.load_accounts(cx);
        if !self.loading_data {
            self.load_data(cx);
        }
    }

    /// Load the table and card data off the UI thread, like validation and
    /// import do: the loader reads the ledger, which blocks. The health
    /// card's findings ride in the same flight, but a health failure only
    /// hides the card — it must not blank the accounts table.
    fn load_data(&mut self, cx: &mut Context<Self>) {
        self.loading_data = true;
        self.data_generation += 1;
        let generation = self.data_generation;
        cx.spawn(async move |this, cx| {
            let (outcome, health) = smol::unblock(|| {
                (
                    data::load_accounts().map_err(|e| e.to_string()),
                    load_health().ok(),
                )
            })
            .await;

            cx.update(|cx| {
                this.update(cx, |this, cx| {
                    if this.data_generation != generation {
                        return;
                    }
                    this.loading_data = false;
                    if let Some(health) = health {
                        this.health = Some(health);
                    }
                    match outcome {
                        Ok(loaded) => {
                            this.accounts_data = Some(loaded);
                        }
                        Err(e) => {
                            this.error = Some(tr!("accounts.load_data_failed", error = e).into());
                        }
                    }
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Re-normalize the raw store without re-fetching, then reload so the
    /// table and the raw-payloads card reflect the new ledger.
    fn replay_normalization(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.success = None;
        self.info = Some(tr!("accounts.replaying").into());
        self.cancel_banner_fade();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = smol::unblock(data::replay_normalization)
                .await
                .map(|outcome| {
                    tr!(
                        "accounts.replayed",
                        periods = outcome.periods,
                        charges = outcome.charges
                    )
                    .to_string()
                })
                .map_err(|e| e.to_string());

            cx.update(|cx| {
                this.update(cx, |this, cx| {
                    match outcome {
                        Ok(message) => {
                            this.success = Some(message);
                            this.error = None;
                            this.info = None;
                            this.schedule_banner_fade(cx);
                            this.load_data(cx);
                        }
                        Err(e) => {
                            this.error = Some(e);
                            this.success = None;
                            this.info = None;
                        }
                    }
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Open the add dialog on the next render — for the app shell, which
    /// switches here from another page and has no window to hand over.
    pub fn request_add_dialog(&mut self, cx: &mut Context<Self>) {
        self.open_add_dialog_requested = true;
        cx.notify();
    }

    fn show_add_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_add_dialog = true;
        self.selected_source = registry::default_source();
        self.fill_status = None;
        self.use_system_credentials = has_system_credentials(self.selected_source);
        self.dialog_error = None;
        self.error = None;
        self.success = None;
        self.info = None;
        dialogs::open(window, cx, |this, dialog, window, cx| {
            this.add_account_dialog(dialog, window, cx)
        });
        cx.notify();
    }

    fn set_source(
        &mut self,
        source: &'static SourceDescriptor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_source = source;
        // Whatever the last fill found was about the source being left.
        self.fill_status = None;
        self.use_system_credentials = has_system_credentials(source);

        // Every label comes from the descriptor, so a new source needs no
        // change here.
        self.ak_input.update(cx, |state, cx| {
            state.set_placeholder(source.access_key_label, window, cx);
        });
        self.sk_input.update(cx, |state, cx| {
            state.set_placeholder(source.secret_key_placeholder(), window, cx);
        });
        self.region_input.update(cx, |state, cx| {
            state.set_placeholder(source.region_placeholder(), window, cx);
            state.set_value(source.default_region.unwrap_or_default(), window, cx);
        });

        cx.notify();
    }

    /// Copy what this machine already has into the form.
    ///
    /// Read here, at the click, rather than kept from when the dialog
    /// opened: an app launched from Finder inherits no shell variables, so
    /// what is worth reading is the credentials file — and either of them
    /// can change while the dialog sits open.
    ///
    /// Only what is actually there is written: a missing secret or region
    /// leaves the field as it was, rather than blanking a value the user
    /// just typed. Finding nothing is reported rather than passed over in
    /// silence, since the places looked in are the answer to why.
    fn fill_from_system(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.selected_source.credentials_from_system() else {
            self.fill_status = Some(FillStatus::NotFound(places_or(self.selected_source)));
            cx.notify();
            return;
        };

        self.ak_input.update(cx, |state, cx| {
            state.set_value(found.access_key, window, cx);
        });
        if let Some(secret_key) = found.secret_key {
            self.sk_input.update(cx, |state, cx| {
                state.set_value(secret_key, window, cx);
            });
        }
        if let Some(region) = found.region {
            self.region_input.update(cx, |state, cx| {
                state.set_value(region, window, cx);
            });
        }

        self.fill_status = Some(FillStatus::Filled(found.origin));
        cx.notify();
    }

    /// The add dialog's choice between this machine's credentials and a
    /// key kept in the keyring, and what the first one means.
    fn render_credential_choice(&self, cx: &Context<Self>) -> impl IntoElement {
        let places = places_or(self.selected_source);
        div()
            .v_flex()
            .gap_1()
            .child(
                Checkbox::new("use-system-credentials")
                    .label(tr!("accounts.use_system"))
                    .checked(self.use_system_credentials)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.use_system_credentials = *checked;
                        this.dialog_error = None;
                        cx.notify();
                    })),
            )
            .child(theme::caption(
                cx,
                if self.use_system_credentials {
                    if cfg!(target_os = "macos") {
                        tr!("accounts.use_system_hint_finder", places = places)
                    } else {
                        tr!("accounts.use_system_hint", places = places)
                    }
                } else {
                    tr!("accounts.enter_key_hint", places = places)
                },
            ))
    }

    /// What the last fill found, once there has been one.
    fn render_fill_status(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .text_xs()
            .when_some(self.fill_status.as_ref(), |el, status| match status {
                FillStatus::Filled(origin) => el
                    .text_color(theme::text_muted(cx))
                    .child(tr!("accounts.filled_from", origin = origin)),
                FillStatus::NotFound(places) => el
                    .text_color(theme::danger(cx))
                    .child(tr!("accounts.not_found_in", places = places)),
            })
    }

    /// The add dialog was dismissed (Escape, Cancel, the close button or the
    /// backdrop), or the page closed it after a save.
    fn add_dialog_closed(&mut self, cx: &mut Context<Self>) {
        self.show_add_dialog = false;
        self.dialog_error = None;
        cx.notify();
    }

    /// Invalidate any pending auto-fade, so an earlier success's timer
    /// cannot clear an in-progress banner. In-progress banners call this
    /// instead of scheduling a fade: they stay up until the action reports.
    fn cancel_banner_fade(&mut self) {
        self.message_generation += 1;
    }

    /// Fade the success/info banners five seconds after they were set; a
    /// banner reassigned in the meantime (newer generation) is left alone.
    /// Error banners persist until the next action answers them.
    fn schedule_banner_fade(&mut self, cx: &mut Context<Self>) {
        self.cancel_banner_fade();
        let generation = self.message_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if this.message_generation == generation {
                    this.success = None;
                    this.info = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn save_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }

        // Get values from input fields
        let name = self.name_input.read(cx).value().to_string();
        let ak = self.ak_input.read(cx).value().to_string();
        let sk = self.sk_input.read(cx).value().to_string();
        let region = self.region_input.read(cx).value().to_string();

        // Validation
        if name.is_empty() {
            self.dialog_error = Some(tr!("accounts.need_name").into());
            cx.notify();
            return;
        }
        // A source whose bill can be imported from a file is usable with no
        // credentials at all, so an empty key is not an error there — it is
        // the normal case for one that has no billing API in this build.
        let system = self.use_system_credentials;
        if system && !has_system_credentials(self.selected_source) {
            self.dialog_error = Some(
                tr!(
                    "accounts.no_system_credentials",
                    places = self
                        .selected_source
                        .credential_places()
                        .join(&rust_i18n::t!("accounts.join_and"))
                )
                .into(),
            );
            cx.notify();
            return;
        }
        // Nothing typed is kept for an account that reads this machine's.
        let (ak, sk) = if system {
            (String::new(), String::new())
        } else {
            (ak, sk)
        };
        if ak.is_empty() && !system && !self.selected_source.credentials_optional() {
            self.dialog_error = Some(
                tr!(
                    "accounts.enter_field",
                    field = self.selected_source.access_key_label
                )
                .into(),
            );
            cx.notify();
            return;
        }
        if sk.is_empty() && !ak.is_empty() && self.selected_source.needs_secret_key() {
            self.dialog_error = Some(
                tr!(
                    "accounts.enter_field",
                    field = self
                        .selected_source
                        .secret_key_label
                        .map(SharedString::from)
                        .unwrap_or_else(|| tr!("accounts.secret_key"))
                )
                .into(),
            );
            cx.notify();
            return;
        }
        // A scope in place of a region is what the credential is good for,
        // so it is required — unless the machine's credentials name it too.
        if let Some(label) = self.selected_source.region_label {
            let from_system = system
                && self
                    .selected_source
                    .credentials_from_system()
                    .is_some_and(|found| found.region.is_some());
            if region.trim().is_empty() && !from_system {
                self.dialog_error = Some(tr!("accounts.enter_field", field = label).into());
                cx.notify();
                return;
            }
        }

        let account = CloudAccount {
            id: Uuid::new_v4().to_string(),
            name,
            source_id: self.selected_source.source_id(),
            region: if region.is_empty() {
                None
            } else {
                Some(region)
            },
            created_at: Utc::now(),
            last_synced_at: None,
            enabled: true,
            // Derived by the save, from the key it is given.
            access_key_hint: None,
            system_credentials: system,
            allow_actions: false,
            export_uri: {
                let uri = self.export_uri_input.read(cx).value().trim().to_string();
                if uri.is_empty() {
                    None
                } else if !uri.starts_with("s3://") {
                    self.dialog_error = Some(tr!("accounts.bad_export_uri").into());
                    cx.notify();
                    return;
                } else {
                    Some(uri)
                }
            },
        };

        // What happens once the account is stored: an account with API
        // credentials fetches its bill right away, so the first thing the
        // user sees is spend rather than an empty row; one read from a
        // file points at the row's Import button.
        let fetch_after_save =
            self.selected_source.fetches_from_api() && (system || !ak.is_empty());
        let import_hint = self
            .selected_source
            .bill_file
            .filter(|_| !fetch_after_save)
            .map(|format| format.display_name);
        let saved = account.clone();

        // The save writes the secret to the OS keyring, which blocks, so
        // it runs off the UI thread with the Save button disabled.
        self.saving = true;
        self.dialog_error = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let outcome = smol::unblock(move || db::save_account(&account, &ak, &sk))
                .await
                .map_err(|e| e.to_string());

            this.update_in(cx, |this, window, cx| {
                this.saving = false;
                match outcome {
                    Ok(_) => {
                        this.error = None;
                        // Dismissed while the save ran: nothing to close,
                        // and the dialog on top may be another one.
                        if this.show_add_dialog {
                            window.close_dialog(cx);
                        }
                        this.add_dialog_closed(cx);
                        if fetch_after_save {
                            this.fetch_first_bill(saved, cx);
                        } else {
                            this.info = None;
                            this.success = Some(match import_hint {
                                Some(format) => {
                                    tr!("accounts.added_import", name = saved.name, format = format)
                                        .into()
                                }
                                None => tr!("accounts.added", name = saved.name).into(),
                            });
                            this.schedule_banner_fade(cx);
                        }
                        this.load_accounts(cx);
                        this.load_data(cx);
                    }
                    Err(e) => {
                        this.dialog_error = Some(tr!("accounts.save_failed", error = e).into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Fetch a just-added account's bill: the current period and the one
    /// before it, as Overview's Refresh would. A failure here is usually a
    /// credential or permission problem, so it is reported on the page —
    /// the account stays saved and can be fixed or refreshed later.
    fn fetch_first_bill(&mut self, account: CloudAccount, cx: &mut Context<Self>) {
        self.success = None;
        self.info = Some(tr!("accounts.added_fetching", name = account.name).into());
        self.cancel_banner_fade();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let name = account.name.clone();
            let account_id = account.id.clone();
            let outcome = smol::unblock(move || data::refresh_account(&account, false))
                .await
                .map_err(|e| e.to_string());

            cx.update(|cx| {
                if outcome.is_ok() {
                    crate::app::clear_account_failure(&account_id, cx);
                }
                this.update(cx, |this, cx| {
                    this.info = None;
                    match outcome {
                        Ok(outcome) => {
                            let charges: usize =
                                outcome.ingested.iter().map(|(_, o)| o.charges).sum();
                            this.error = None;
                            this.success = Some(if outcome.ingested.is_empty() {
                                tr!("accounts.added_no_bill", name = name).into()
                            } else {
                                tr!("accounts.added_fetched", name = name, charges = charges).into()
                            });
                            this.schedule_banner_fade(cx);
                        }
                        Err(e) => {
                            this.success = None;
                            this.error = Some(
                                tr!("accounts.added_fetch_failed", name = name, error = e).into(),
                            );
                        }
                    }
                    // The ledger moved: the row now shows a fetch time and
                    // the status bar a sync. Reloading through the shell
                    // refreshes both, and whichever page the user has moved
                    // on to meanwhile.
                    crate::app::request_reload(cx);
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Delete an account, and with `with_history` its billing history
    /// first: were the account row to go and the history fail, the history
    /// would be left with nothing on this page to delete it from.
    fn delete_account(&mut self, account_id: &str, with_history: bool, cx: &mut Context<Self>) {
        // One delete per account at a time: the row's button is disabled
        // while this is in flight.
        let account_id = account_id.to_string();
        if !self.deleting_ids.insert(account_id.clone()) {
            return;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let id = account_id.clone();
            let outcome = smol::unblock(move || {
                if with_history {
                    data::delete_account_history(&id)?;
                }
                db::delete_account(&id)
            })
            .await
            .map_err(|e| e.to_string());

            cx.update(|cx| {
                if outcome.is_ok() {
                    crate::app::account_deleted(&account_id, cx);
                }
                this.update(cx, |this, cx| {
                    this.deleting_ids.remove(&account_id);
                    match outcome {
                        Ok(_) => {
                            this.success = Some(if with_history {
                                tr!("accounts.deleted_with_history").into()
                            } else {
                                tr!("accounts.deleted").into()
                            });
                            this.info = None;
                            this.schedule_banner_fade(cx);
                        }
                        Err(e) => {
                            this.error = Some(tr!("accounts.delete_failed", error = e).into());
                            this.info = None;
                        }
                    }
                    // Totals and the status bar's source count moved.
                    crate::app::request_reload(cx);
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Delete the billing history an earlier account delete left behind.
    fn delete_orphaned_history(&mut self, account_id: &str, cx: &mut Context<Self>) {
        let account_id = account_id.to_string();
        if !self.deleting_ids.insert(account_id.clone()) {
            return;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let id = account_id.clone();
            let outcome = smol::unblock(move || data::delete_account_history(&id))
                .await
                .map_err(|e| e.to_string());

            cx.update(|cx| {
                this.update(cx, |this, cx| {
                    this.deleting_ids.remove(&account_id);
                    match outcome {
                        Ok(charges) => {
                            this.success =
                                Some(tr!("accounts.history_deleted", charges = charges).into());
                            this.info = None;
                            this.schedule_banner_fade(cx);
                        }
                        Err(e) => {
                            this.error =
                                Some(tr!("accounts.history_delete_failed", error = e).into());
                            this.info = None;
                        }
                    }
                    crate::app::request_reload(cx);
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Ask before deleting: the confirmation dialog names what goes and
    /// that there is no undo, so a stray click cannot remove anything.
    fn ask_delete(&mut self, pending: PendingDelete, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_delete = Some(pending);
        self.delete_history = false;
        dialogs::open_alert(window, cx, |this, alert, _, cx| {
            this.delete_confirm(alert, cx)
        });
    }

    fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        match self.pending_delete.take() {
            Some(PendingDelete::Account(id)) => self.delete_account(&id, self.delete_history, cx),
            Some(PendingDelete::History(id)) => self.delete_orphaned_history(&id, cx),
            None => {}
        }
    }

    fn validate_account(&mut self, account: &CloudAccount, cx: &mut Context<Self>) {
        let Some(descriptor) = account.descriptor() else {
            self.error = Some(tr!("accounts.unknown_source", name = account.name).into());
            self.success = None;
            self.info = None;
            cx.notify();
            return;
        };

        let account_name = account.name.clone();
        // The one moment a keyring read is warranted: the user asked for a
        // request to be signed.
        let context = match db::account_context(account, descriptor) {
            Ok(context) => context,
            Err(e) => {
                self.error =
                    Some(tr!("accounts.cannot_validate", name = account_name, error = e).into());
                self.success = None;
                self.info = None;
                cx.notify();
                return;
            }
        };

        // One validation per account at a time: the row's button is
        // disabled while this is in flight.
        let account_id = account.id.clone();
        if !self.validating_ids.insert(account_id.clone()) {
            return;
        }

        // Show validating status
        self.info = Some(tr!("accounts.validating", name = account_name).into());
        self.error = None;
        self.success = None;
        self.cancel_banner_fade();
        cx.notify();

        // Use standard thread to handle sync HTTP requests
        let (tx, rx) = std::sync::mpsc::channel::<Result<bool, String>>();

        let validate = move || {
            let result = descriptor
                .client(context)
                .and_then(|source| source.validate_credentials())
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
        };

        // A blocking HTTP call must not stall a frame, so the desktop puts it
        // on a thread. The browser has no thread to put it on and no request
        // to make — its client answers without one — so the work runs where
        // it stands.
        #[cfg(not(target_family = "wasm"))]
        std::thread::spawn(validate);
        #[cfg(target_family = "wasm")]
        validate();

        // Use gpui spawn to check results
        cx.spawn(async move |this, cx| {
            // Wait for result in background thread
            let validation_result = smol::unblock(move || {
                rx.recv_timeout(std::time::Duration::from_secs(30))
                    .unwrap_or(Err(tr!("accounts.validation_timeout").into()))
            })
            .await;

            cx.update(|cx| {
                this.update(cx, |this, cx| {
                    this.validating_ids.remove(&account_id);
                    // The account may have been deleted while the request
                    // was out; its result has no row to report against.
                    if this.accounts.iter().any(|a| a.id == account_id) {
                        this.info = None;
                        match validation_result {
                            Ok(true) => {
                                this.success =
                                    Some(tr!("accounts.validated", name = account_name).into());
                                this.error = None;
                                this.schedule_banner_fade(cx);
                            }
                            Ok(false) => {
                                this.error =
                                    Some(tr!("accounts.invalid", name = account_name).into());
                                this.success = None;
                            }
                            Err(e) => {
                                this.error =
                                    Some(tr!("accounts.validation_failed", error = e).into());
                                this.success = None;
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
            });
        })
        .detach();
    }

    /// Import a bill export the user downloaded from their console.
    ///
    /// The file picker is opened here rather than a path being typed,
    /// because the file is a download whose name the user did not choose.
    /// The import itself is blocking — it reads a file, writes Parquet and
    /// replaces a month in the ledger — so it runs on a thread, like
    /// validation does.
    fn import_bill_file(&mut self, account: &CloudAccount, cx: &mut Context<Self>) {
        let Some(descriptor) = account.descriptor() else {
            self.error = Some(tr!("accounts.unknown_source", name = account.name).into());
            self.success = None;
            self.info = None;
            cx.notify();
            return;
        };
        let Some(format) = descriptor.bill_file else {
            self.error =
                Some(tr!("accounts.no_bill_export", source = descriptor.display_name).into());
            self.success = None;
            self.info = None;
            cx.notify();
            return;
        };

        // One import per account at a time: the row's button is disabled
        // while the picker and the import are in flight.
        let account_id = account.id.clone();
        if !self.importing_ids.insert(account_id.clone()) {
            return;
        }

        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr!("accounts.import")),
        });

        self.error = None;
        self.success = None;
        self.info = Some(
            tr!(
                "accounts.choose_file",
                format = format.display_name,
                extensions = format.extension_hint()
            )
            .into(),
        );
        self.cancel_banner_fade();
        cx.notify();

        let account = account.clone();
        cx.spawn(async move |this, cx| {
            let outcome: Result<String, String> = async {
                let path = match chosen.await {
                    Ok(Ok(Some(paths))) => paths.into_iter().next(),
                    // Cancelled: leave the account list exactly as it was.
                    Ok(Ok(None)) | Err(_) => return Ok(String::new()),
                    Ok(Err(e)) => {
                        return Err(tr!("accounts.picker_failed", error = e).into());
                    }
                };
                let Some(path) = path else {
                    return Ok(String::new());
                };

                let name = account.name.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(
                        crate::ingest::import_bill_file(&account, &path).map_err(|e| e.to_string()),
                    );
                });

                smol::unblock(move || {
                    rx.recv_timeout(std::time::Duration::from_secs(300))
                        .unwrap_or_else(|_| Err(tr!("accounts.import_timeout").into()))
                })
                .await
                .map(|outcome| {
                    // Say which months were replaced, not merely that
                    // something was imported: the export supersedes those
                    // months rather than adding to them.
                    tr!(
                        "accounts.imported",
                        charges = outcome.charges(),
                        name = name,
                        format = outcome.format,
                        periods = outcome.period_labels()
                    )
                    .to_string()
                })
            }
            .await;

            let still_exists = cx.update(|cx| {
                this.update(cx, |this, cx| {
                    this.importing_ids.remove(&account_id);
                    cx.notify();
                    // The account may have been deleted while the
                    // picker or the import was out; its result has no
                    // row to report against.
                    this.accounts.iter().any(|a| a.id == account_id)
                })
                .unwrap_or(false)
            });

            if still_exists {
                report(&this, cx, outcome);
            }
        })
        .detach();
    }

    /// The billing-source picker: real buttons, so the choice is keyboard
    /// reachable and focus visible, with the selected source still
    /// controlled by the view.
    fn render_source_selector(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .h_flex()
            .gap_2()
            .flex_wrap()
            .children(registry::all().iter().map(|source| {
                let is_selected = source.id == self.selected_source.id;

                Button::new(SharedString::from(format!("source-{}", source.id)))
                    .label(source.short_name)
                    .when(!source.fetches_from_api(), |button| {
                        button.tooltip(tr!("accounts.import_only_tooltip"))
                    })
                    .when(is_selected, |button| button.primary())
                    .when(!is_selected, |button| {
                        button.custom(theme::outline_variant(cx)).card_outline(cx)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_source(source, window, cx);
                    }))
            }))
    }

    /// Where the selected source's credential comes from and what it must
    /// be allowed to do, with the setup guide one click away. Sources read
    /// from a file say so in the form below instead.
    fn render_setup_hint(&self, cx: &Context<Self>) -> impl IntoElement {
        let hint = setup_hint(self.selected_source.id);
        div().when_some(hint, |el, (text, anchor)| {
            // Stacked, not a wrapping row: a row would not let the text
            // shrink, and it would run past the dialog's edge.
            el.pt_1()
                .v_flex()
                .items_start()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::text_muted(cx))
                        .child(text),
                )
                .child(
                    Button::new("setup-guide")
                        .label(tr!("accounts.setup_guide"))
                        .link()
                        .small()
                        .on_click(move |_, _, cx| {
                            cx.open_url(&format!("{POLICIES_URL}#{anchor}"));
                        }),
                )
        })
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let account_count = self.accounts.len();

        div()
            .w_full()
            .h_flex()
            .justify_between()
            .items_center()
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(theme::page_title(cx, tr!("nav.accounts")))
                    .child(theme::caption(
                        cx,
                        tr!("accounts.subtitle", n = account_count),
                    )),
            )
            .child(
                Button::new("add")
                    .label(tr!("palette.add_account"))
                    .custom(theme::outline_variant(cx))
                    .card_outline(cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.show_add_dialog(window, cx);
                    })),
            )
    }

    /// The accounts table: a header row plus one row per configured source.
    /// Validate / Import / Delete live on the row, so this table is the
    /// single place an account appears.
    fn render_accounts_table(&self, cx: &Context<Self>) -> impl IntoElement {
        let card = theme::card(cx).w_full().p_5().v_flex().child(
            div()
                .w_full()
                .h_flex()
                .items_center()
                .gap_4()
                .pb_2()
                .child(theme::header_cell(cx, tr!("accounts.col_account")).w(rems(COLUMN_REMS[0])))
                .child(theme::header_cell(cx, tr!("overview.col_source")).w(rems(COLUMN_REMS[1])))
                .child(theme::header_cell(cx, tr!("accounts.col_reports")).w(rems(COLUMN_REMS[2])))
                .child(
                    theme::header_cell(cx, tr!("accounts.col_mtd_bal"))
                        .w(rems(COLUMN_REMS[3]))
                        .text_right(),
                )
                .child(
                    theme::header_cell(cx, tr!("accounts.col_last_fetch")).w(rems(COLUMN_REMS[4])),
                )
                .child(theme::header_cell(cx, tr!("accounts.col_state")).w(rems(COLUMN_REMS[5])))
                // The row's buttons name themselves; the lane stays reserved.
                .child(div().w(rems(COLUMN_REMS[6]))),
        );

        match &self.accounts_data {
            None => card.child(
                div()
                    .w_full()
                    .py_6()
                    .flex()
                    .justify_center()
                    .child(theme::caption(cx, tr!("accounts.loading"))),
            ),
            Some(loaded) if loaded.accounts.is_empty() => card.child(
                div()
                    .w_full()
                    .py_6()
                    .flex()
                    .justify_center()
                    .child(theme::caption(cx, tr!("accounts.empty"))),
            ),
            Some(loaded) => card.children(
                loaded
                    .accounts
                    .iter()
                    .map(|row| self.render_table_row(row, &loaded.currency, cx)),
            ),
        }
    }

    fn render_table_row(
        &self,
        row: &data::AccountRowData,
        currency: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        // The management actions need the stored account the row came from.
        let account = self.accounts.iter().find(|a| a.id == row.id).cloned();
        let descriptor = account.as_ref().and_then(|a| a.descriptor());
        let account_for_validate = if descriptor.is_some_and(|source| source.fetches_from_api()) {
            account.clone()
        } else {
            None
        };
        let account_for_import = if descriptor.is_some_and(|source| source.imports_bill_file()) {
            account.clone()
        } else {
            None
        };
        let validate_id = row.id.clone();
        let import_id = row.id.clone();
        let delete_id = row.id.clone();

        // Balance-reporting sources have no MTD to show; their number is
        // the balance itself.
        let mtd = if row.is_snapshot {
            match &row.balance {
                Some((amount, currency)) => format_balance(*amount, currency),
                None => "—".to_string(),
            }
        } else {
            fmt::amount(row.mtd, currency)
        };

        let last_sync = row
            .last_sync
            .map(fmt::relative_time)
            .unwrap_or_else(|| tr!("accounts.never").into());
        // `last_sync` is the last success; a failure since then shows
        // under it, with the provider's reason on hover.
        let failure = self.refresh_failure(&row.id, cx);

        let detail_id = row.id.clone();

        div()
            .w_full()
            .h_flex()
            .items_center()
            .gap_4()
            .py_3()
            .border_t_1()
            .border_color(theme::card_border(cx))
            .child(
                div()
                    .w(rems(COLUMN_REMS[0]))
                    // The account name is the drill-down affordance: it
                    // opens the Account detail page.
                    .id(SharedString::from(format!("account-detail-{}", row.id)))
                    .cursor_pointer()
                    .v_flex()
                    .child(
                        div()
                            .id(SharedString::from(format!("account-name-{}", row.id)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent(cx))
                            // The drill-down affordance reads on hover: the
                            // name deepens and underlines like a link.
                            .hover(|style| {
                                style
                                    .text_color(theme::accent_hover(cx))
                                    .text_decoration_1()
                                    .text_decoration_color(theme::accent_hover(cx))
                            })
                            .child(row.name.clone()),
                    )
                    // Demo rows sit in the same table and totals as real
                    // ones; the pill keeps them from being mistaken.
                    .when(row.id.starts_with(crate::demo_data::DEMO_PREFIX), |el| {
                        el.child(
                            div()
                                .pt_0p5()
                                .flex()
                                .child(theme::pill_outline(cx, tr!("overview.demo"))),
                        )
                    })
                    // Absent for an account stored before the hint was
                    // recorded; it appears the next time the account's
                    // credentials are actually used.
                    .when_some(
                        account.as_ref().and_then(|a| {
                            if a.system_credentials {
                                Some(tr!("accounts.system_credentials").to_string())
                            } else {
                                a.masked_access_key()
                                    .map(|masked| format!("AK: {}", masked))
                            }
                        }),
                        |el, masked| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(theme::text_muted(cx))
                                    .child(masked),
                            )
                        },
                    )
                    .role(Role::Link)
                    .aria_label(row.name.clone())
                    .tab_index(0)
                    .on_key_down({
                        let detail_id = detail_id.clone();
                        move |event, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                crate::app::navigate_to_account(detail_id.clone(), cx);
                            }
                        }
                    })
                    .on_click(move |_, _, cx| {
                        crate::app::navigate_to_account(detail_id.clone(), cx)
                    }),
            )
            .child(
                div()
                    // Wide enough for "Amazon Web Services" on one line;
                    // nowrap + ellipsis instead of a 3-line wrap.
                    .w(rems(COLUMN_REMS[1]))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(theme::text_primary(cx))
                    .child(row.provider.clone()),
            )
            .child(
                div()
                    .w(rems(COLUMN_REMS[2]))
                    .text_sm()
                    .text_color(theme::text_muted(cx))
                    .child(row.source_kind.clone()),
            )
            .child(
                div()
                    .w(rems(COLUMN_REMS[3]))
                    .text_right()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text_primary(cx))
                    .child(mtd),
            )
            .child(
                div()
                    .w(rems(COLUMN_REMS[4]))
                    .v_flex()
                    .text_sm()
                    .text_color(theme::text_muted(cx))
                    .child(last_sync)
                    .when_some(failure, |el, reason| {
                        el.child(
                            div()
                                .id(SharedString::from(format!("refresh-failure-{}", row.id)))
                                .flex()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::danger(cx))
                                        .child(tr!("accounts.failing")),
                                )
                                .tooltip(move |window, cx| {
                                    Tooltip::new(tr!("accounts.failing_tooltip", reason = reason))
                                        .build(window, cx)
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .w(rems(COLUMN_REMS[5]))
                    // A flex parent, so the pill hugs its label instead of
                    // stretching across the lane.
                    .flex()
                    .child(render_state_link(&row.id, row.state, cx)),
            )
            .child(
                div()
                    .w(rems(COLUMN_REMS[6]))
                    .h_flex()
                    .gap_1()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    // Fixed slots, so Import and Delete hold their column in a
                    // row that has no Validate.
                    .child(
                        div()
                            .w(rems(4.75))
                            .when_some(account_for_validate, |el, account| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "validate-{}",
                                        validate_id
                                    )))
                                    .label(tr!("accounts.validate"))
                                    .accessibility_label(tr!(
                                        "accounts.a11y_validate",
                                        name = row.name
                                    ))
                                    .ghost()
                                    .small()
                                    .disabled(self.validating_ids.contains(&row.id))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.validate_account(&account, cx);
                                    })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(rems(4.0))
                            .when_some(account_for_import, |el, account| {
                                el.child(
                                    Button::new(SharedString::from(format!(
                                        "import-{}",
                                        import_id
                                    )))
                                    .label(tr!("accounts.import"))
                                    .accessibility_label(tr!(
                                        "accounts.a11y_import",
                                        name = row.name
                                    ))
                                    .ghost()
                                    .small()
                                    .disabled(self.importing_ids.contains(&row.id))
                                    .tooltip(tr!("accounts.import_tooltip"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.import_bill_file(&account, cx);
                                    })),
                                )
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("delete-{}", delete_id)))
                            .label(tr!("common.delete"))
                            .accessibility_label(tr!("accounts.a11y_delete", name = row.name))
                            .danger()
                            .ghost()
                            .small()
                            .disabled(self.deleting_ids.contains(&row.id))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.ask_delete(
                                    PendingDelete::Account(delete_id.clone()),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    /// The two cards under the table: paid-API budget and raw payloads.
    fn render_bottom_cards(&self, cx: &Context<Self>) -> impl IntoElement {
        let (budget_used, budget_ceiling, budget_spent) = self
            .accounts_data
            .as_ref()
            .map(|loaded| {
                (
                    loaded.budget.used,
                    loaded.budget.ceiling,
                    loaded.budget.spent,
                )
            })
            .unwrap_or((0, data::API_CALL_CEILING, 0.0));
        let budget_fill = (budget_used as f32 / budget_ceiling.max(1) as f32).clamp(0.0, 1.0);
        let budget_body = format!(
            "CloudBridge has spent {} on paid API fetches this month, one call \
             per stale period.",
            fmt::amount(budget_spent, "USD")
        );

        let raw_body = match &self.accounts_data {
            Some(loaded) => tr!(
                "accounts.raw_body",
                size = format_bytes(loaded.raw.bytes),
                path = loaded.raw.path.display()
            ),
            None => tr!("accounts.reading_raw"),
        };

        div()
            .w_full()
            // Plain flex, not h_flex: h_flex centres the cards on the
            // cross axis, while the default stretch keeps both cards the
            // same height.
            .flex()
            .flex_row()
            .gap_4()
            .child(
                theme::card(cx)
                    .flex_1()
                    // min_w_0: the card must shrink below its content
                    // instead of pushing the row past the viewport.
                    .min_w_0()
                    .p_5()
                    .v_flex()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary(cx))
                            .child(tr!("accounts.api_budget")),
                    )
                    .child(theme::caption(cx, budget_body))
                    .child(
                        div()
                            .w_full()
                            .h_2()
                            .rounded_full()
                            .bg(theme::card_border(cx))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(budget_fill))
                                    .rounded_full()
                                    .bg(theme::olive(cx)),
                            ),
                    )
                    .child(theme::caption(
                        cx,
                        tr!(
                            "accounts.api_budget_caption",
                            used = budget_used,
                            ceiling = budget_ceiling
                        ),
                    )),
            )
            .child(
                theme::card(cx)
                    .flex_1()
                    // min_w_0: the raw-store path below is long and has
                    // unbreakable segments; without this the card forces
                    // the row wider than the viewport and is clipped.
                    .min_w_0()
                    .p_5()
                    .v_flex()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::text_primary(cx))
                            .child(tr!("accounts.raw_payloads")),
                    )
                    // Middle ellipsis keeps the tail of the path visible no
                    // matter how deep the data directory is.
                    .child(theme::caption(cx, raw_body).text_ellipsis_middle())
                    .child(
                        div().child(
                            Button::new("replay-normalization")
                                .label(tr!("accounts.replay"))
                                .outline()
                                .custom(
                                    ButtonCustomVariant::new(cx)
                                        .color(theme::accent(cx))
                                        .hover(theme::alert_tint(cx))
                                        .active(theme::alert_tint(cx)),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.replay_normalization(cx);
                                })),
                        ),
                    ),
            )
    }

    /// Billing history that outlived its account: a delete that kept it, or
    /// one from before the choice existed. It still counts in every total,
    /// so it is shown, with a way to remove it. Absent when there is none.
    fn render_orphaned_histories(&self, cx: &Context<Self>) -> AnyElement {
        let Some(loaded) = self
            .accounts_data
            .as_ref()
            .filter(|l| !l.orphans.is_empty())
        else {
            return div().into_any_element();
        };
        let currency = loaded.currency.as_str();

        theme::card(cx)
            .w_full()
            .p_5()
            .v_flex()
            .gap_3()
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .child(theme::section_title(cx, tr!("accounts.orphans_title")))
                    .child(theme::caption(cx, tr!("accounts.orphans_caption"))),
            )
            .children(loaded.orphans.iter().map(|history| {
                let id = history.account_id.clone();
                let deleting = self.deleting_ids.contains(&id);
                div()
                    .w_full()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .min_w_0()
                            .v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme::text_primary(cx))
                                    .child(format!("{} {}", history.provider, history.account_id))
                                    .text_ellipsis(),
                            )
                            .child(theme::caption(cx, history_summary(history, currency))),
                    )
                    .child(
                        Button::new(SharedString::from(format!("delete-history-{}", id)))
                            .label(tr!("accounts.delete_history"))
                            .ghost()
                            .danger()
                            .small()
                            .disabled(deleting)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.ask_delete(PendingDelete::History(id.clone()), window, cx);
                            })),
                    )
            }))
            .into_any_element()
    }

    /// The Data health card under the accounts table: findings across every
    /// account, untagged usage among them, worst first.
    /// Hidden until the first load lands, so the page does not flash it.
    /// Dismiss persists every finding's key, shown or not, and hides the
    /// card; the loader filters dismissed findings out, so only a genuinely
    /// new finding brings the card back.
    fn render_health_card(&self, cx: &Context<Self>) -> AnyElement {
        let Some(health) = &self.health else {
            return div().into_any_element();
        };
        let currency = self
            .accounts_data
            .as_ref()
            .map(|loaded| loaded.currency.as_str())
            .unwrap_or("USD");

        let mut findings: Vec<Finding> = health.issues.iter().map(Finding::Issue).collect();
        findings.extend(health.untagged.as_ref().map(Finding::Untagged));
        // Stable, so the loader's order holds within a severity.
        findings.sort_by_key(|finding| data_health::severity_rank(finding.severity()));
        let rows = findings
            .iter()
            .map(|finding| match finding {
                Finding::Issue(issue) => {
                    data_health::render_issue_row(issue, currency, cx).into_any_element()
                }
                Finding::Untagged(untagged) => {
                    render_untagged_finding(untagged, currency, cx).into_any_element()
                }
            })
            .collect();
        let dismiss_keys = health.dismiss_keys.clone();

        HealthCard::new("accounts-health", rows)
            .expanded(self.health_expanded)
            .on_toggle(cx.listener(|this, _, _, cx| {
                this.health_expanded = !this.health_expanded;
                cx.notify();
            }))
            .on_dismiss(cx.listener(move |this, _, _, cx| {
                if let Err(e) = data::dismiss_quality_issues(&dismiss_keys) {
                    tracing::warn!("Could not persist the data-quality dismissal: {}", e);
                }
                this.health = None;
                cx.notify();
            }))
            .into_any_element()
    }

    /// The add-account form. Enter saves, like the Save button; the dialog
    /// stays open until the save lands, so a validation error shows next
    /// to what was typed.
    fn add_account_dialog(
        &mut self,
        dialog: Dialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let view = cx.entity().downgrade();
        dialog
            .title(tr!("accounts.add_title"))
            .w(rems(32.).to_pixels(window.rem_size()))
            .max_h(rems(37.5))
            .on_close(cx.listener(|this, _, _, cx| this.add_dialog_closed(cx)))
            .on_ok(move |_, window, cx| {
                view.update(cx, |this, cx| this.save_account(window, cx))
                    .ok();
                false
            })
            .child(
                div()
                    .v_flex()
                    .gap_4()
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(div().text_sm().child(tr!("accounts.provider")))
                            .child(self.render_source_selector(cx))
                            .child(self.render_setup_hint(cx)),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap_1()
                            .child(div().text_sm().child(tr!("accounts.name")))
                            .child(Input::new(&self.name_input)),
                    )
                    // A source with no billing API in this build has
                    // nothing to sign, so the form does not ask for a
                    // secret it would only file away unused. Its bill
                    // arrives through Import instead.
                    .when(self.selected_source.fetches_from_api(), |el| {
                        el.when(self.selected_source.local_credentials.is_some(), |el| {
                            el.child(self.render_credential_choice(cx))
                        })
                        .when(!self.use_system_credentials, |el| {
                            el.child(
                                div()
                                    .v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_sm()
                                            .child(self.selected_source.access_key_label),
                                    )
                                    .child(Input::new(&self.ak_input)),
                            )
                            .when_some(self.selected_source.secret_key_label, |el, label| {
                                el.child(
                                    div()
                                        .v_flex()
                                        .gap_1()
                                        .child(div().text_sm().child(label))
                                        .child(Input::new(&self.sk_input)),
                                )
                            })
                            .child(theme::caption(cx, keyring_note()))
                        })
                        .when_some(self.selected_source.region_field(), |el, label| {
                            el.child(
                                div()
                                    .v_flex()
                                    .gap_1()
                                    .child(div().text_sm().child(label))
                                    .child(Input::new(&self.region_input)),
                            )
                        })
                        // An AWS account can be backed by its own
                        // Data Exports (FOCUS) export instead of
                        // Cost Explorer: the export is resource-level
                        // and free to read, the API is neither.
                        .when(self.selected_source.id == "AWS", |el| {
                            el.child(
                                div()
                                    .v_flex()
                                    .gap_1()
                                    .child(div().text_sm().child(tr!("accounts.export_uri")))
                                    .child(Input::new(&self.export_uri_input))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::text_muted(cx))
                                            .child(tr!("accounts.export_uri_hint")),
                                    ),
                            )
                        })
                    })
                    .when_some(
                        self.selected_source
                            .bill_file
                            .filter(|_| !self.selected_source.fetches_from_api()),
                        |el, format| {
                            el.child(div().text_sm().text_color(theme::text_muted(cx)).child(tr!(
                                "accounts.no_credentials_needed",
                                format = format.display_name,
                                origin = format.origin_hint
                            )))
                        },
                    )
                    // Offered whether or not a key was seen when the
                    // dialog opened: that look decides only whether
                    // "Use this machine's credentials" starts ticked,
                    // and an app launched from Finder inherits no
                    // shell variables, so the button looks again —
                    // environment, then credentials file — when
                    // clicked.
                    .when(
                        self.selected_source.local_credentials.is_some()
                            && !self.use_system_credentials,
                        |el| {
                            el.child(
                                div()
                                    .h_flex()
                                    .gap_2()
                                    .justify_between()
                                    .items_center()
                                    .child(self.render_fill_status(cx))
                                    .child(
                                        Button::new("fill-from-system")
                                            .label(tr!("accounts.fill_from_system"))
                                            .ghost()
                                            .tooltip(tr!("accounts.fill_tooltip"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.fill_from_system(window, cx);
                                            })),
                                    ),
                            )
                        },
                    ),
            )
            .footer(
                DialogFooter::new()
                    .gap_2()
                    // Beside the buttons rather than at the end of the body,
                    // which scrolls: an error below the fold reads as a
                    // button that did nothing.
                    .when_some(self.dialog_error.clone(), |el, error| {
                        el.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .line_height(relative(1.4))
                                .text_color(theme::danger(cx))
                                .child(error),
                        )
                    })
                    .child(
                        Button::new("cancel")
                            .label(tr!("common.cancel"))
                            .ghost()
                            .on_click(|_, window, cx| window.dispatch_action(Box::new(Cancel), cx)),
                    )
                    .child(
                        Button::new("save")
                            .label(tr!("common.save"))
                            .primary()
                            .disabled(self.saving)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_account(window, cx);
                            })),
                    ),
            )
    }

    /// The delete confirmation: names what goes and that there is no undo.
    /// Deleting an account offers its billing history too, and says what
    /// happens to it either way — kept history still counts in every total.
    fn delete_confirm(&mut self, alert: AlertDialog, cx: &mut Context<Self>) -> AlertDialog {
        let Some(pending) = &self.pending_delete else {
            return alert;
        };
        let (PendingDelete::Account(id) | PendingDelete::History(id)) = pending;
        let currency = self
            .accounts_data
            .as_ref()
            .map(|loaded| loaded.currency.as_str())
            .unwrap_or("USD");
        let history = self
            .accounts_data
            .as_ref()
            .and_then(|loaded| loaded.histories.iter().find(|h| &h.account_id == id));

        let (title, body) = match pending {
            PendingDelete::Account(_) => {
                let name = self
                    .accounts
                    .iter()
                    .find(|account| &account.id == id)
                    .map(|account| account.name.clone())
                    .unwrap_or_else(|| tr!("accounts.this_account").into());
                (
                    tr!("accounts.delete_title", name = name).to_string(),
                    tr!("accounts.delete_body").to_string(),
                )
            }
            PendingDelete::History(_) => (
                tr!("accounts.delete_history_title").to_string(),
                tr!(
                    "accounts.delete_history_body",
                    history = history
                        .map(|h| history_summary(h, currency))
                        .unwrap_or_else(|| tr!("accounts.this_history").into())
                )
                .to_string(),
            ),
        };
        // Only an account with something in the ledger has a choice to make.
        let history_choice = match (pending, history) {
            (PendingDelete::Account(_), Some(history)) if history.charges > 0 => Some(history),
            _ => None,
        };

        let view = cx.entity().downgrade();

        alert
            .title(title)
            .description(body)
            .button_props(
                DialogButtonProps::default()
                    .ok_text(tr!("common.delete"))
                    .ok_variant(ButtonVariant::Danger)
                    .show_cancel(true),
            )
            .on_ok(move |_, _, cx| {
                view.update(cx, |this, cx| this.confirm_delete(cx)).ok();
                true
            })
            .on_close(cx.listener(|this, _, _, cx| {
                this.pending_delete = None;
                cx.notify();
            }))
            .when_some(history_choice, |el, history| {
                let consequence = if self.delete_history {
                    tr!(
                        "accounts.history_removed_too",
                        history = history_summary(history, currency)
                    )
                } else {
                    tr!(
                        "accounts.history_stays",
                        history = history_summary(history, currency)
                    )
                };
                el.child(
                    div()
                        .v_flex()
                        .gap_1()
                        // Apart from the description: a choice, not more of
                        // the same sentence.
                        .pt_3()
                        .child(
                            Checkbox::new("delete-account-history")
                                .label(tr!("accounts.also_delete_history"))
                                .checked(self.delete_history)
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.delete_history = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(theme::caption(cx, consequence)),
                )
            })
    }

    fn render_messages(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .when_some(self.error.clone(), |el, error| {
                el.child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded_md()
                        .bg(theme::danger_bg(cx))
                        .text_color(theme::danger(cx))
                        .child(error),
                )
            })
            .when_some(self.success.clone(), |el, success| {
                el.child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded_md()
                        .bg(theme::success_bg(cx))
                        .text_color(theme::success(cx))
                        .child(success),
                )
            })
            .when_some(self.info.clone(), |el, info| {
                el.child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded_md()
                        .bg(theme::card_bg(cx))
                        .text_color(theme::text_muted(cx))
                        .child(info),
                )
            })
    }
}

/// Put the outcome of a background action on screen.
///
/// An `Ok` with an empty message is a cancellation: the messages are
/// cleared and nothing is claimed to have happened.
fn report(view: &WeakEntity<AccountsView>, cx: &mut AsyncApp, outcome: Result<String, String>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            match outcome {
                Ok(message) if message.is_empty() => {
                    view.success = None;
                    view.error = None;
                    view.info = None;
                }
                Ok(message) => {
                    view.success = Some(message);
                    view.error = None;
                    view.info = None;
                    view.schedule_banner_fade(cx);
                    // The ledger moved, and the row shows a sync time.
                    view.load_accounts(cx);
                    view.load_data(cx);
                }
                Err(e) => {
                    view.error = Some(e);
                    view.success = None;
                    view.info = None;
                }
            }
            cx.notify();
        })
        .ok();
    });
}

/// A prepaid balance in its own currency, e.g. `¥8.14 left`.
fn format_balance(amount: f64, currency: &str) -> String {
    tr!(
        "accounts.balance_left",
        amount = fmt::amount(amount, currency)
    )
    .into()
}

/// A byte size as GB, MB, KB, or B, whichever reads whole-ish.
/// A history in one phrase, sentence-initial: how many charges over which
/// months, and the usage they add to totals. Shared by the delete dialog and
/// the left-behind-history card, so both describe it the same way.
fn history_summary(history: &query::LedgerAccount, currency: &str) -> String {
    let months = match (&history.first_period, &history.last_period) {
        (Some(first), Some(last)) if first == last => {
            tr!("accounts.history_in", month = first).to_string()
        }
        (Some(first), Some(last)) => {
            tr!("accounts.history_from_to", first = first, last = last).to_string()
        }
        _ => String::new(),
    };
    if history.charges == 0 {
        return tr!("accounts.balance_history").into();
    }
    let charges = match history.charges {
        1 => tr!("accounts.one_charge"),
        n => tr!("accounts.n_charges", n = n),
    };
    tr!(
        "accounts.history_summary",
        charges = charges,
        months = months,
        usage = fmt::amount(history.usage_cost, currency)
    )
    .into()
}

fn format_bytes(bytes: u64) -> String {
    const GB: u64 = 1 << 30;
    const MB: u64 = 1 << 20;
    const KB: u64 = 1 << 10;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{} KB", bytes / KB)
    } else {
        format!("{} B", bytes)
    }
}

/// The state badge, which leads to the alert behind it when one does.
fn render_state_link(account_id: &str, state: data::AccountState, cx: &App) -> AnyElement {
    let badge = render_state(state, cx);
    if !matches!(
        state,
        data::AccountState::Anomaly | data::AccountState::LowBalance
    ) {
        return badge.into_any_element();
    }
    badge
        .id(SharedString::from(format!("state-{account_id}")))
        .role(Role::Link)
        .aria_label(state.label())
        .tab_index(0)
        .cursor_pointer()
        .tooltip(|window, cx| Tooltip::new(tr!("accounts.state_tooltip")).build(window, cx))
        .on_key_down(|event, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                crate::app::navigate_to(crate::app::CurrentView::Alerts, cx);
            }
        })
        .on_click(|_, _, cx| crate::app::navigate_to(crate::app::CurrentView::Alerts, cx))
        .into_any_element()
}

/// The STATE column: problems get a pill in their severity's colours,
/// untagged spend an outline pill, healthy plain muted text.
fn render_state(state: data::AccountState, cx: &App) -> Div {
    match state {
        data::AccountState::Anomaly => {
            theme::pill(state.label(), theme::alert_tint(cx), theme::danger(cx))
        }
        data::AccountState::LowBalance => theme::pill(
            state.label(),
            theme::warning_bg(cx),
            theme::warning_text(cx),
        ),
        data::AccountState::UntaggedSpend => theme::pill_outline(cx, state.label()),
        data::AccountState::Healthy => div()
            .text_sm()
            .text_color(theme::text_muted(cx))
            .child(state.label()),
    }
}

impl Render for AccountsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.open_add_dialog_requested) {
            // After this frame: opening a dialog updates `Root`.
            cx.defer_in(window, |this, window, cx| this.show_add_dialog(window, cx));
        }
        div()
            .size_full()
            .relative()
            .bg(theme::app_bg(cx))
            // The table grows one row per account, so the page owns a
            // scroll region. The dialog overlays the page and therefore
            // stays outside it.
            .child(
                div()
                    .size_full()
                    .v_flex()
                    .gap_6()
                    .p_8()
                    .overflow_y_scrollbar()
                    .child(self.render_header(cx))
                    .child(self.render_messages(cx))
                    .child(self.render_accounts_table(cx))
                    .child(self.render_health_card(cx))
                    .child(self.render_orphaned_histories(cx))
                    .child(self.render_bottom_cards(cx)),
            )
    }
}

// ==================== Data health ====================
//
// The health card's loader lives here, next to the card that renders it,
// like the account detail page's drill-down loader does: the checks are a
// handful of small ledger queries that need no home in `data.rs`. The
// issue-row rendering is `pub(super)` so the account detail page renders
// its findings the same way.

/// The untagged-usage finding's data: the period's usage with no business-line
/// tag, its share of all usage, and the largest services behind it.
struct UntaggedSummary {
    /// The severity the ledger gave the untagged-usage check — a warning
    /// once untagged usage passes a fifth of the period's usage.
    severity: IssueSeverity,
    amount: f64,
    /// Share of the period's usage, 0..=1.
    share: f64,
    /// `provider service` and amount, largest first, at most three.
    top_services: Vec<(String, f64)>,
}

/// Everything the Data health card renders.
struct AccountsHealth {
    /// The period's findings, untagged usage excepted (it carries its
    /// services, so it has its own type), worst severity first. Findings the user dismissed are
    /// already filtered out.
    issues: Vec<DataQualityIssue>,
    untagged: Option<UntaggedSummary>,
    /// The dismissal keys of everything shown — every issue row's
    /// `{kind}:{billing_period}` plus the untagged finding's
    /// `untagged_usage:{period}` — so the card's Dismiss button can
    /// persist them all in one click.
    dismiss_keys: Vec<String>,
}

/// Load the health card's data. Blocking; the view wraps it in the same
/// `smol::unblock` as the table load.
///
/// Findings the user already dismissed (`{kind}:{billing_period}` in the
/// app-state database) are filtered out here, so a reload cannot bring
/// them back — the card resurfaces only findings that are new.
fn load_health() -> anyhow::Result<AccountsHealth> {
    let period = BillingPeriod::containing(Utc::now());
    let dismissed = data::dismissed_quality_keys();
    // One period key per account, as the attribution page's drill-down
    // builds them; the checks run per distinct billing period so accounts
    // sharing a period are not double-counted.
    let mut periods: Vec<String> = Vec::new();
    for account in db::get_all_accounts()? {
        let label = ingest::period_key(&account, &period).billing_period;
        if !periods.contains(&label) {
            periods.push(label);
        }
    }

    let mut issues = Vec::new();
    let mut dismiss_keys = Vec::new();
    let mut untagged_amount = 0.0;
    let mut untagged_usage_total = 0.0;
    let mut untagged_severity = IssueSeverity::Info;
    let mut top_services: Vec<(String, f64)> = Vec::new();
    for label in &periods {
        let period_issues = query::data_quality_issues(label, data::BUSINESS_LINE_TAG)?;
        let (usage, _) = query::usage_and_credits(label)?;
        // A dismissed untagged finding takes its period out of its
        // totals entirely — amount, share denominator, and service list.
        let untagged_dismissed = dismissed.contains(&format!(
            "{}:{}",
            DataQualityKind::UntaggedUsage.as_str(),
            label
        ));
        if !untagged_dismissed {
            untagged_usage_total += usage;
            top_services.extend(
                query::untagged_usage_by_service(label, data::BUSINESS_LINE_TAG, 3)?
                    .into_iter()
                    .map(|row| {
                        let service = row.service.unwrap_or_else(|| "Other".to_string());
                        (format!("{} {}", row.provider, service), row.amount)
                    }),
            );
        }
        for issue in &period_issues {
            let key = issue.dismissal_key(label);
            if dismissed.contains(&key) {
                continue;
            }
            if issue.kind == DataQualityKind::UntaggedUsage {
                untagged_amount += issue.affected_amount.unwrap_or(0.0);
                if data_health::severity_rank(issue.severity)
                    < data_health::severity_rank(untagged_severity)
                {
                    untagged_severity = issue.severity;
                }
            } else {
                issues.push(issue.clone());
            }
            dismiss_keys.push(key);
        }
    }

    // Untagged usage is summed across periods above, not listed per period.
    issues.sort_by_key(|issue| data_health::severity_rank(issue.severity));
    top_services.sort_by(|a, b| b.1.total_cmp(&a.1));
    top_services.truncate(3);

    let untagged = (untagged_amount > 0.0).then(|| UntaggedSummary {
        severity: untagged_severity,
        amount: untagged_amount,
        share: if untagged_usage_total > 0.0 {
            untagged_amount / untagged_usage_total
        } else {
            0.0
        },
        top_services,
    });

    Ok(AccountsHealth {
        issues,
        untagged,
        dismiss_keys,
    })
}

/// The untagged-usage finding: a finding row like the others, then the
/// largest services behind it and where to fix it, inset to the message
/// column so the card keeps one leading edge.
fn render_untagged_finding(untagged: &UntaggedSummary, currency: &str, cx: &App) -> Div {
    div()
        .v_flex()
        .child(data_health::issue_row(
            untagged.severity,
            tr!(
                "accounts.untagged_finding",
                tag = data::BUSINESS_LINE_TAG,
                pct = format!("{:.1}", untagged.share * 100.0)
            )
            .to_string(),
            Some(untagged.amount),
            currency,
            cx,
        ))
        .child(
            div()
                .v_flex()
                .gap_2()
                // The finding row's icon slot (size_8) plus its gap (gap_3),
                // so the details start on the message's edge.
                .pl_11()
                .pb_2()
                .child(div().v_flex().children(untagged.top_services.iter().map(
                    |(name, amount)| {
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .text_color(theme::text_muted(cx))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(name.clone()),
                            )
                            .child(div().flex_shrink_0().child(fmt::amount(*amount, currency)))
                    },
                )))
                .child(theme::caption(
                    cx,
                    tr!("accounts.tag_hint", tag = data::BUSINESS_LINE_TAG),
                ))
                // The template lives on the Query page, which the browser
                // demo does not offer: there is no SQL engine under it.
                .when(cfg!(not(target_family = "wasm")), |el| {
                    el.child(
                        div().flex().child(
                            Button::new("open-untagged-query")
                                .label(tr!("accounts.open_query_template"))
                                .outline()
                                .tooltip(tr!("accounts.query_template_tooltip"))
                                .on_click(|_, _, cx| match data::unallocated_query() {
                                    Some(sql) => crate::app::open_query(sql.to_string(), cx),
                                    None => {
                                        crate::app::navigate_to(crate::app::CurrentView::Query, cx)
                                    }
                                }),
                        ),
                    )
                }),
        )
}

/// A row of the Data health card.
enum Finding<'a> {
    Issue(&'a DataQualityIssue),
    Untagged(&'a UntaggedSummary),
}

impl Finding<'_> {
    fn severity(&self) -> IssueSeverity {
        match self {
            Finding::Issue(issue) => issue.severity,
            Finding::Untagged(untagged) => untagged.severity,
        }
    }
}
