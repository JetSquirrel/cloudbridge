//! AWS EC2 Query API client for guarded instance power management.
//!
//! Talks directly to `https://ec2.<region>.amazonaws.com/` using SigV4 over
//! `ureq` + `quick-xml` (Version `2016-11-15`), avoiding an AWS SDK dependency.
//! Only three actions are exposed: `DescribeInstances`, `StopInstances`, and
//! `StartInstances`. Never `TerminateInstances`.

use anyhow::{anyhow, bail, Result};

use super::http;
use super::sigv4::{sha256_hex, sigv4_authorization, uri_encode, SigV4Request};

const EC2_API_VERSION: &str = "2016-11-15";

/// Live metadata read from `ec2:DescribeInstances` right before an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ec2InstanceInfo {
    pub instance_id: String,
    pub state: String,
    pub instance_type: Option<String>,
    pub root_device_type: Option<String>,
    /// `"spot"` for Spot instances, `None` for On-Demand.
    pub instance_lifecycle: Option<String>,
    pub tags: Vec<(String, String)>,
}

impl Ec2InstanceInfo {
    /// The `Name` tag, if present and non-empty.
    pub fn name(&self) -> Option<&str> {
        self.tags
            .iter()
            .find(|(k, _)| k == "Name")
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.trim().is_empty())
    }
}

/// Outcome of a `StopInstances` or `StartInstances` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ec2PowerOutcome {
    /// `DryRun=true` succeeded (`DryRunOperation`): IAM permissions are valid.
    DryRunPassed,
    /// The real mutation was accepted by EC2.
    Transitioned {
        previous_state: String,
        current_state: String,
    },
}

/// Minimal EC2 Query API client for one AWS region.
pub struct Ec2Client {
    access_key_id: String,
    secret_access_key: String,
    region: String,
}

impl Ec2Client {
    pub fn new(access_key_id: String, secret_access_key: String, region: String) -> Self {
        Self {
            access_key_id,
            secret_access_key,
            region,
        }
    }

    /// Read the instance's live state, type, lifecycle, root device, and tags.
    pub fn describe_instance(&self, instance_id: &str) -> Result<Ec2InstanceInfo> {
        let params = vec![
            ("Action", "DescribeInstances"),
            ("InstanceId.1", instance_id),
            ("Version", EC2_API_VERSION),
        ];
        let (status, body) = self.post_query(&params)?;
        if !(200..300).contains(&status) {
            return Err(format_ec2_error(status, &body, "ec2:DescribeInstances"));
        }
        parse_describe_instances(&body, instance_id)
    }

    /// Stop an EC2 instance (or check permissions when `dry_run` is true).
    pub fn stop_instance(&self, instance_id: &str, dry_run: bool) -> Result<Ec2PowerOutcome> {
        self.power_action("StopInstances", "ec2:StopInstances", instance_id, dry_run)
    }

    /// Start an EC2 instance (or check permissions when `dry_run` is true).
    pub fn start_instance(&self, instance_id: &str, dry_run: bool) -> Result<Ec2PowerOutcome> {
        self.power_action("StartInstances", "ec2:StartInstances", instance_id, dry_run)
    }

    fn power_action(
        &self,
        action: &str,
        iam_action: &str,
        instance_id: &str,
        dry_run: bool,
    ) -> Result<Ec2PowerOutcome> {
        let mut params = vec![
            ("Action", action),
            ("InstanceId.1", instance_id),
            ("Version", EC2_API_VERSION),
        ];
        if dry_run {
            params.push(("DryRun", "true"));
        }
        let (status, body) = self.post_query(&params)?;
        if dry_run {
            if let Some(code) = parse_error_code(&body) {
                if code == "DryRunOperation" {
                    return Ok(Ec2PowerOutcome::DryRunPassed);
                }
            }
        }
        if !(200..300).contains(&status) {
            return Err(format_ec2_error(status, &body, iam_action));
        }
        parse_power_response(&body, instance_id)
    }

    fn post_query(&self, params: &[(&str, &str)]) -> Result<(u16, String)> {
        if !valid_region(&self.region) {
            bail!("Invalid AWS region: {:?}", self.region);
        }
        let host = format!("ec2.{}.amazonaws.com", self.region);
        let url = format!("https://{host}/");
        let body = params
            .iter()
            .map(|(k, v)| format!("{}={}", uri_encode(k), uri_encode(v)))
            .collect::<Vec<_>>()
            .join("&");

        let amz_date = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let payload_hash = sha256_hex(body.as_bytes());
        let content_type = "application/x-www-form-urlencoded; charset=utf-8";
        let headers = vec![
            ("content-type".to_string(), content_type.to_string()),
            ("host".to_string(), host),
            ("x-amz-date".to_string(), amz_date.clone()),
        ];
        let auth = sigv4_authorization(&SigV4Request {
            service: "ec2",
            region: &self.region,
            key_id: &self.access_key_id,
            secret: &self.secret_access_key,
            method: "POST",
            path: "/",
            query: &[],
            headers: &headers,
            amz_date: &amz_date,
            payload_hash: &payload_hash,
        });

        let agent = http::agent(http::API_TIMEOUT);
        let mut response = agent
            .post(&url)
            .header("Content-Type", content_type)
            .header("x-amz-date", &amz_date)
            .header("Authorization", &auth)
            .send(body.as_bytes())
            .map_err(|e| http::request_failed("EC2 request failed", e))?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| anyhow!("Failed to read EC2 response: {e}"))?;
        Ok((status, text))
    }
}

fn valid_region(region: &str) -> bool {
    !region.is_empty()
        && region.len() <= 32
        && region
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

// ==================== XML Parsing ====================

#[derive(serde::Deserialize)]
struct DescribeInstancesResponse {
    #[serde(rename = "reservationSet", default)]
    reservation_set: ReservationSet,
}

#[derive(serde::Deserialize, Default)]
struct ReservationSet {
    #[serde(rename = "item", default)]
    items: Vec<ReservationItem>,
}

#[derive(serde::Deserialize)]
struct ReservationItem {
    #[serde(rename = "instancesSet", default)]
    instances_set: InstancesSet,
}

#[derive(serde::Deserialize, Default)]
struct InstancesSet {
    #[serde(rename = "item", default)]
    items: Vec<InstanceItem>,
}

#[derive(serde::Deserialize)]
struct InstanceItem {
    #[serde(rename = "instanceId")]
    instance_id: String,
    #[serde(rename = "instanceState")]
    instance_state: InstanceState,
    #[serde(rename = "instanceType")]
    instance_type: Option<String>,
    #[serde(rename = "rootDeviceType")]
    root_device_type: Option<String>,
    #[serde(rename = "instanceLifecycle")]
    instance_lifecycle: Option<String>,
    #[serde(rename = "tagSet", default)]
    tag_set: TagSet,
}

#[derive(serde::Deserialize)]
struct InstanceState {
    #[serde(rename = "name")]
    name: String,
}

#[derive(serde::Deserialize, Default)]
struct TagSet {
    #[serde(rename = "item", default)]
    items: Vec<TagItem>,
}

#[derive(serde::Deserialize)]
struct TagItem {
    #[serde(rename = "key")]
    key: String,
    #[serde(rename = "value", default)]
    value: String,
}

#[derive(serde::Deserialize)]
struct PowerActionResponse {
    #[serde(rename = "instancesSet", default)]
    instances_set: PowerInstancesSet,
}

#[derive(serde::Deserialize, Default)]
struct PowerInstancesSet {
    #[serde(rename = "item", default)]
    items: Vec<PowerInstanceItem>,
}

#[derive(serde::Deserialize)]
struct PowerInstanceItem {
    #[serde(rename = "instanceId")]
    instance_id: String,
    #[serde(rename = "currentState")]
    current_state: InstanceState,
    #[serde(rename = "previousState")]
    previous_state: InstanceState,
}

#[derive(serde::Deserialize)]
struct Ec2ErrorResponse {
    #[serde(rename = "Errors", default)]
    errors: Ec2Errors,
}

#[derive(serde::Deserialize, Default)]
struct Ec2Errors {
    #[serde(rename = "Error", default)]
    items: Vec<Ec2ErrorItem>,
}

#[derive(serde::Deserialize)]
struct Ec2ErrorItem {
    #[serde(rename = "Code", default)]
    code: String,
    #[serde(rename = "Message", default)]
    message: String,
}

fn parse_describe_instances(xml: &str, expected_id: &str) -> Result<Ec2InstanceInfo> {
    let parsed: DescribeInstancesResponse = quick_xml::de::from_str(xml)
        .map_err(|e| anyhow!("Could not parse EC2 DescribeInstances response: {e}"))?;
    let item = parsed
        .reservation_set
        .items
        .into_iter()
        .flat_map(|r| r.instances_set.items)
        .find(|i| i.instance_id == expected_id)
        .ok_or_else(|| anyhow!("EC2 instance {expected_id} was not found in this region"))?;
    Ok(Ec2InstanceInfo {
        instance_id: item.instance_id,
        state: item.instance_state.name,
        instance_type: item.instance_type,
        root_device_type: item.root_device_type,
        instance_lifecycle: item.instance_lifecycle,
        tags: item
            .tag_set
            .items
            .into_iter()
            .map(|t| (t.key, t.value))
            .collect(),
    })
}

fn parse_power_response(xml: &str, expected_id: &str) -> Result<Ec2PowerOutcome> {
    let parsed: PowerActionResponse =
        quick_xml::de::from_str(xml).map_err(|e| anyhow!("Could not parse EC2 response: {e}"))?;
    let item = parsed
        .instances_set
        .items
        .into_iter()
        .find(|i| i.instance_id == expected_id)
        .ok_or_else(|| anyhow!("EC2 response did not include instance {expected_id}"))?;
    Ok(Ec2PowerOutcome::Transitioned {
        previous_state: item.previous_state.name,
        current_state: item.current_state.name,
    })
}

fn parse_error_code(xml: &str) -> Option<String> {
    quick_xml::de::from_str::<Ec2ErrorResponse>(xml)
        .ok()
        .and_then(|r| r.errors.items.into_iter().next())
        .map(|e| e.code)
}

fn format_ec2_error(status: u16, xml: &str, iam_action: &str) -> anyhow::Error {
    if let Ok(parsed) = quick_xml::de::from_str::<Ec2ErrorResponse>(xml) {
        if let Some(err) = parsed.errors.items.into_iter().next() {
            if err.code == "UnauthorizedOperation" {
                return http::status_failed(
                    403,
                    format!(
                        "AWS denied {iam_action} (UnauthorizedOperation). Grant `{iam_action}` on this IAM identity to perform this action."
                    ),
                );
            }
            return http::status_failed(
                status,
                format!("EC2 {} ({}): {}", err.code, status, err.message),
            );
        }
    }
    let snippet: String = xml.chars().take(200).collect();
    http::status_failed(status, format!("EC2 API failed (HTTP {status}): {snippet}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESCRIBE_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<DescribeInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
  <requestId>req-1</requestId>
  <reservationSet>
    <item>
      <instancesSet>
        <item>
          <instanceId>i-0abc1234</instanceId>
          <instanceState><code>16</code><name>running</name></instanceState>
          <instanceType>m5.large</instanceType>
          <rootDeviceType>ebs</rootDeviceType>
          <tagSet>
            <item><key>Name</key><value>staging-api</value></item>
            <item><key>env</key><value>staging</value></item>
          </tagSet>
        </item>
      </instancesSet>
    </item>
  </reservationSet>
</DescribeInstancesResponse>"#;

    const STOP_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<StopInstancesResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
  <requestId>req-2</requestId>
  <instancesSet>
    <item>
      <instanceId>i-0abc1234</instanceId>
      <currentState><code>64</code><name>stopping</name></currentState>
      <previousState><code>16</code><name>running</name></previousState>
    </item>
  </instancesSet>
</StopInstancesResponse>"#;

    const DRY_RUN_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Response>
  <Errors>
    <Error>
      <Code>DryRunOperation</Code>
      <Message>Request would have succeeded, but DryRun flag is set.</Message>
    </Error>
  </Errors>
  <RequestID>req-3</RequestID>
</Response>"#;

    const UNAUTHORIZED_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Response>
  <Errors>
    <Error>
      <Code>UnauthorizedOperation</Code>
      <Message>You are not authorized to perform this operation.</Message>
    </Error>
  </Errors>
</Response>"#;

    #[test]
    fn describe_instances_parses_state_type_and_tags() {
        let info = parse_describe_instances(DESCRIBE_XML, "i-0abc1234").unwrap();
        assert_eq!(info.instance_id, "i-0abc1234");
        assert_eq!(info.state, "running");
        assert_eq!(info.instance_type.as_deref(), Some("m5.large"));
        assert_eq!(info.root_device_type.as_deref(), Some("ebs"));
        assert_eq!(info.instance_lifecycle, None);
        assert_eq!(info.name(), Some("staging-api"));
        assert_eq!(info.tags.len(), 2);
    }

    #[test]
    fn stop_instances_parses_state_transition() {
        let outcome = parse_power_response(STOP_XML, "i-0abc1234").unwrap();
        assert_eq!(
            outcome,
            Ec2PowerOutcome::Transitioned {
                previous_state: "running".to_string(),
                current_state: "stopping".to_string(),
            }
        );
    }

    #[test]
    fn dry_run_and_unauthorized_errors_are_recognized() {
        assert_eq!(
            parse_error_code(DRY_RUN_XML).as_deref(),
            Some("DryRunOperation")
        );
        let err = format_ec2_error(403, UNAUTHORIZED_XML, "ec2:StopInstances");
        assert!(err.to_string().contains("ec2:StopInstances"));
        assert_eq!(http::kind_of(&err), Some(http::FailureKind::Denied));
    }
}
