//! Guarded FinOps actions on cloud resources (desktop only).
//!
//! CloudBridge is strictly read-only by default. Actions require:
//! 1. Opt-in via `AppConfig::enable_cloud_actions` in Settings.
//! 2. A live pre-flight (`DescribeInstances` + `DryRun=true`) to verify
//!    current state, IAM permissions, and blast-radius guardrails (Spot,
//!    instance-store, ASG, EKS, production tags).
//! 3. Explicit confirmation in the UI (typing the instance ID for Stop).
//! 4. Local audit logging in `action_audit` for every attempt.

use anyhow::{anyhow, bail, Result};
use chrono::Utc;

use crate::cloud::aws_ec2::{Ec2Client, Ec2InstanceInfo, Ec2PowerOutcome};
use crate::cloud::CloudAccount;
use crate::model::{
    ActionAudit, ActionRisk, ActionRiskLevel, Ec2ActionResult, Ec2PowerAction, Ec2Preflight,
};

/// Whether cloud write actions are currently opted in via Settings.
pub fn is_enabled() -> bool {
    crate::config::load_config()
        .map(|c| c.enable_cloud_actions)
        .unwrap_or(false)
}

/// Recent local audit records, newest first.
pub fn recent_audits(limit: usize) -> Result<Vec<ActionAudit>> {
    crate::db::recent_action_audits(limit)
}

/// Normalize an inventory resource id (full ARN or bare `i-...`) to the bare
/// EC2 instance id (`i-...`).
pub fn ec2_instance_id(resource_id: &str) -> Option<&str> {
    let key = crate::analytics::insights::resource_key(resource_id);
    key.starts_with("i-").then_some(key)
}

/// Run a live pre-flight check for stopping or starting an EC2 instance:
/// - Verifies `enable_cloud_actions` is turned on.
/// - Finds the configured AWS account that can describe the instance.
/// - Runs `ec2:DescribeInstances` + `DryRun=true`.
/// - Assesses safety guardrails (Spot, instance-store, ASG, EKS, prod tags).
pub fn preflight_ec2(
    region: &str,
    resource_id: &str,
    action: Ec2PowerAction,
) -> Result<Ec2Preflight> {
    if !is_enabled() {
        bail!("Cloud actions are disabled. Enable them in Settings first.");
    }
    let instance_id = ec2_instance_id(resource_id)
        .ok_or_else(|| anyhow!("Not a valid EC2 instance ID: {resource_id:?}"))?;

    let (account, client, info) = find_ec2_account(region, instance_id)?;
    let risks = assess_ec2_risks(&info, action);
    let has_block = risks.iter().any(|r| r.level == ActionRiskLevel::Blocked);

    // Only run DryRun when the instance isn't already hard-blocked (e.g.
    // already stopped, terminated, Spot, or instance-store).
    let (dry_run_ok, dry_run_error) = if has_block {
        (false, None)
    } else {
        let dry = match action {
            Ec2PowerAction::Stop => client.stop_instance(instance_id, true),
            Ec2PowerAction::Start => client.start_instance(instance_id, true),
        };
        match dry {
            Ok(Ec2PowerOutcome::DryRunPassed) => (true, None),
            Ok(Ec2PowerOutcome::Transitioned { .. }) => (true, None),
            Err(e) => (false, Some(e.to_string())),
        }
    };

    Ok(Ec2Preflight {
        account_id: account.id,
        account_name: account.name,
        region: region.to_string(),
        instance_id: info.instance_id.clone(),
        instance_name: info.name().map(str::to_string),
        instance_type: info.instance_type,
        live_state: info.state,
        action,
        dry_run_ok,
        dry_run_error,
        risks,
    })
}

/// Execute a confirmed EC2 Stop or Start action and write an audit record.
pub fn execute_ec2(
    account_id: &str,
    region: &str,
    instance_id: &str,
    action: Ec2PowerAction,
) -> Result<Ec2ActionResult> {
    if !is_enabled() {
        bail!("Cloud actions are disabled. Enable them in Settings first.");
    }
    let instance_id = ec2_instance_id(instance_id)
        .ok_or_else(|| anyhow!("Not a valid EC2 instance ID: {instance_id:?}"))?;

    let account = crate::db::get_all_accounts()?
        .into_iter()
        .find(|a| a.id == account_id)
        .ok_or_else(|| anyhow!("AWS account {account_id:?} was not found"))?;
    if !account.allow_actions {
        bail!(
            "Cloud actions are locked for account {}. Unlock it in Settings → Cloud actions first.",
            account.name
        );
    }
    let descriptor = account
        .descriptor()
        .ok_or_else(|| anyhow!("No descriptor for account {}", account.name))?;
    let creds = crate::db::account_context(&account, descriptor)?;
    let client = Ec2Client::new(
        creds.access_key_id,
        creds.secret_access_key,
        region.to_string(),
    );

    // Re-check live state & hard blocks right before mutating.
    let info = client.describe_instance(instance_id)?;
    let risks = assess_ec2_risks(&info, action);
    if let Some(block) = risks.iter().find(|r| r.level == ActionRiskLevel::Blocked) {
        let msg = block.message.clone();
        record_audit(
            account_id,
            region,
            instance_id,
            action,
            "blocked",
            Some(info.state),
            None,
            Some(msg.clone()),
        );
        bail!("{msg}");
    }

    let outcome = match action {
        Ec2PowerAction::Stop => client.stop_instance(instance_id, false),
        Ec2PowerAction::Start => client.start_instance(instance_id, false),
    };

    match outcome {
        Ok(Ec2PowerOutcome::Transitioned {
            previous_state,
            current_state,
        }) => {
            record_audit(
                account_id,
                region,
                instance_id,
                action,
                "succeeded",
                Some(previous_state.clone()),
                Some(current_state.clone()),
                None,
            );
            tracing::info!(
                "Action {}: {} in {} ({} -> {})",
                action.as_str(),
                instance_id,
                region,
                previous_state,
                current_state
            );
            Ok(Ec2ActionResult {
                instance_id: instance_id.to_string(),
                previous_state,
                current_state,
            })
        }
        Ok(Ec2PowerOutcome::DryRunPassed) => {
            bail!(
                "Unexpected DryRun response when executing {}",
                action.as_str()
            )
        }
        Err(e) => {
            let msg = e.to_string();
            record_audit(
                account_id,
                region,
                instance_id,
                action,
                "failed",
                Some(info.state),
                None,
                Some(msg),
            );
            Err(e)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn record_audit(
    account_id: &str,
    region: &str,
    resource_id: &str,
    action: Ec2PowerAction,
    status: &str,
    before_state: Option<String>,
    after_state: Option<String>,
    error: Option<String>,
) {
    let entry = ActionAudit {
        id: uuid::Uuid::new_v4().to_string(),
        created_at: Utc::now(),
        provider: "AWS".to_string(),
        account_id: account_id.to_string(),
        region: region.to_string(),
        resource_id: resource_id.to_string(),
        action: action.as_str().to_string(),
        status: status.to_string(),
        before_state,
        after_state,
        error,
    };
    if let Err(e) = crate::db::record_action_audit(&entry) {
        tracing::warn!("Could not write action audit record: {e}");
    }
}

/// Find the configured AWS account that owns `instance_id` in `region`.
fn find_ec2_account(
    region: &str,
    instance_id: &str,
) -> Result<(CloudAccount, Ec2Client, Ec2InstanceInfo)> {
    let all_aws: Vec<CloudAccount> = crate::db::get_all_accounts()?
        .into_iter()
        .filter(|a| {
            a.enabled
                && a.source_id.as_str() == "AWS"
                && !a.id.starts_with(crate::ledger::demo::DEMO_PREFIX)
        })
        .collect();
    if all_aws.is_empty() {
        bail!("No enabled AWS account is configured to run this action.");
    }
    let aws_accounts: Vec<CloudAccount> = all_aws.into_iter().filter(|a| a.allow_actions).collect();
    if aws_accounts.is_empty() {
        bail!(
            "No AWS account has cloud actions enabled. Enable actions for the target account in Settings → Cloud actions first."
        );
    }

    let mut last_error = None;
    for account in aws_accounts {
        let Some(descriptor) = account.descriptor() else {
            continue;
        };
        let creds = match crate::db::account_context(&account, descriptor) {
            Ok(creds) => creds,
            Err(e) => {
                last_error = Some(e);
                continue;
            }
        };
        let client = Ec2Client::new(
            creds.access_key_id,
            creds.secret_access_key,
            region.to_string(),
        );
        match client.describe_instance(instance_id) {
            Ok(info) => return Ok((account, client, info)),
            Err(e) => last_error = Some(e),
        }
    }

    Err(last_error.unwrap_or_else(|| {
        anyhow!("Could not locate EC2 instance {instance_id} in {region} across configured AWS accounts")
    }))
}

/// Evaluate safety guardrails from live EC2 metadata and tags.
/// Pure function so every guardrail is unit-tested without touching AWS.
pub fn assess_ec2_risks(info: &Ec2InstanceInfo, action: Ec2PowerAction) -> Vec<ActionRisk> {
    let mut risks = Vec::new();
    let state = info.state.as_str();

    // State guards.
    match (action, state) {
        (Ec2PowerAction::Stop, "stopped" | "stopping") => risks.push(ActionRisk {
            level: ActionRiskLevel::Blocked,
            code: "already_stopped",
            message: rust_i18n::t!("actions.risk_already_stopped", state = state).into_owned(),
        }),
        (Ec2PowerAction::Start, "running" | "pending") => risks.push(ActionRisk {
            level: ActionRiskLevel::Blocked,
            code: "already_running",
            message: rust_i18n::t!("actions.risk_already_running", state = state).into_owned(),
        }),
        (_, "terminated" | "shutting-down") => risks.push(ActionRisk {
            level: ActionRiskLevel::Blocked,
            code: "terminated",
            message: rust_i18n::t!("actions.risk_terminated", state = state).into_owned(),
        }),
        _ => {}
    }

    if action == Ec2PowerAction::Stop {
        // Spot instances cannot be stopped in general (or terminate on stop).
        if info
            .instance_lifecycle
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("spot"))
        {
            risks.push(ActionRisk {
                level: ActionRiskLevel::Blocked,
                code: "spot",
                message: rust_i18n::t!("actions.risk_spot").into_owned(),
            });
        }

        // Instance-store root volumes lose data on stop (and AWS refuses stop).
        if info
            .root_device_type
            .as_deref()
            .is_some_and(|d| d.eq_ignore_ascii_case("instance-store"))
        {
            risks.push(ActionRisk {
                level: ActionRiskLevel::Blocked,
                code: "instance_store",
                message: rust_i18n::t!("actions.risk_instance_store").into_owned(),
            });
        }

        // Auto Scaling Group / EKS / Karpenter nodes.
        if let Some((_, group)) = info
            .tags
            .iter()
            .find(|(k, _)| k == "aws:autoscaling:groupName")
        {
            risks.push(ActionRisk {
                level: ActionRiskLevel::Warning,
                code: "asg",
                message: rust_i18n::t!("actions.risk_asg", group = group).into_owned(),
            });
        }

        let is_k8s = info.tags.iter().any(|(k, _)| {
            k == "eks:cluster-name"
                || k.starts_with("kubernetes.io/cluster/")
                || k.starts_with("karpenter.sh/")
        });
        if is_k8s {
            risks.push(ActionRisk {
                level: ActionRiskLevel::Warning,
                code: "eks",
                message: rust_i18n::t!("actions.risk_eks").into_owned(),
            });
        }

        // Production tags.
        let is_prod = info.tags.iter().any(|(k, v)| {
            let kl = k.to_ascii_lowercase();
            let vl = v.to_ascii_lowercase();
            matches!(kl.as_str(), "env" | "environment" | "stage" | "tier")
                && (vl == "prod" || vl == "production" || vl.starts_with("prod-"))
        });
        if is_prod {
            risks.push(ActionRisk {
                level: ActionRiskLevel::Warning,
                code: "prod_tag",
                message: rust_i18n::t!("actions.risk_prod_tag").into_owned(),
            });
        }
    }

    risks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(state: &str, tags: &[(&str, &str)]) -> Ec2InstanceInfo {
        Ec2InstanceInfo {
            instance_id: "i-0123456789abcdef0".to_string(),
            state: state.to_string(),
            instance_type: Some("m5.large".to_string()),
            root_device_type: Some("ebs".to_string()),
            instance_lifecycle: None,
            tags: tags
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        }
    }

    #[test]
    fn extracts_ec2_instance_id_from_arn_or_bare_id() {
        assert_eq!(
            ec2_instance_id("arn:aws:ec2:us-east-1:123456789012:instance/i-0abc1234"),
            Some("i-0abc1234")
        );
        assert_eq!(ec2_instance_id("i-0abc1234"), Some("i-0abc1234"));
        assert_eq!(ec2_instance_id("vol-0abc1234"), None);
    }

    #[test]
    fn normal_running_dev_instance_has_no_risks() {
        let info = instance("running", &[("Name", "dev-box"), ("env", "dev")]);
        assert!(assess_ec2_risks(&info, Ec2PowerAction::Stop).is_empty());
    }

    #[test]
    fn spot_and_instance_store_are_hard_blocked_for_stop() {
        let mut spot = instance("running", &[]);
        spot.instance_lifecycle = Some("spot".to_string());
        let risks = assess_ec2_risks(&spot, Ec2PowerAction::Stop);
        assert!(risks
            .iter()
            .any(|r| r.code == "spot" && r.level == ActionRiskLevel::Blocked));

        let mut store = instance("running", &[]);
        store.root_device_type = Some("instance-store".to_string());
        let risks = assess_ec2_risks(&store, Ec2PowerAction::Stop);
        assert!(risks
            .iter()
            .any(|r| r.code == "instance_store" && r.level == ActionRiskLevel::Blocked));
    }

    #[test]
    fn asg_eks_and_prod_tags_raise_warnings_for_stop() {
        let info = instance(
            "running",
            &[
                ("aws:autoscaling:groupName", "web-asg"),
                ("eks:cluster-name", "prod-cluster"),
                ("Environment", "production"),
            ],
        );
        let risks = assess_ec2_risks(&info, Ec2PowerAction::Stop);
        let codes: Vec<&str> = risks.iter().map(|r| r.code).collect();
        assert_eq!(codes, vec!["asg", "eks", "prod_tag"]);
        assert!(risks.iter().all(|r| r.level == ActionRiskLevel::Warning));
    }

    #[test]
    fn already_stopped_or_terminated_instances_are_blocked() {
        let stopped = instance("stopped", &[]);
        assert!(assess_ec2_risks(&stopped, Ec2PowerAction::Stop)
            .iter()
            .any(|r| r.code == "already_stopped" && r.level == ActionRiskLevel::Blocked));
        assert!(assess_ec2_risks(&stopped, Ec2PowerAction::Start).is_empty());

        let terminated = instance("terminated", &[]);
        assert!(assess_ec2_risks(&terminated, Ec2PowerAction::Start)
            .iter()
            .any(|r| r.code == "terminated" && r.level == ActionRiskLevel::Blocked));
    }
}
