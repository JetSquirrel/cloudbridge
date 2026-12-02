//! Browser stub for cloud actions: the web demo is read-only.

use anyhow::{bail, Result};

use crate::model::{ActionAudit, Ec2ActionResult, Ec2PowerAction, Ec2Preflight};

pub fn is_enabled() -> bool {
    false
}

pub fn recent_audits(_limit: usize) -> Result<Vec<ActionAudit>> {
    Ok(Vec::new())
}

pub fn ec2_instance_id(resource_id: &str) -> Option<&str> {
    let key = crate::analytics::insights::resource_key(resource_id);
    key.starts_with("i-").then_some(key)
}

pub fn preflight_ec2(
    _region: &str,
    _resource_id: &str,
    _action: Ec2PowerAction,
) -> Result<Ec2Preflight> {
    bail!("Cloud actions are not available in the browser demo.")
}

pub fn execute_ec2(
    _account_id: &str,
    _region: &str,
    _instance_id: &str,
    _action: Ec2PowerAction,
) -> Result<Ec2ActionResult> {
    bail!("Cloud actions are not available in the browser demo.")
}
