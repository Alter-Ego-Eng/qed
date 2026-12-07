//! Target profiles (`profiles/*.toml`). Unknown keys and values are errors, so
//! a typo can never silently change a platform decision.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    /// The metamodels a self-hosting profile generates from.
    #[serde(default)]
    pub models: Vec<String>,
    /// Where a self-hosting profile writes its output.
    pub output: Option<String>,
    pub cartridges: Vec<String>,
    pub deployment: Option<Deployment>,
    pub database: Option<Database>,
    pub security: Option<Security>,
    pub observability: Option<Observability>,
    pub scaling: Option<Scaling>,
}

impl Profile {
    pub fn parse(text: &str) -> Result<Profile, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Compose,
    Kubernetes,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deployment {
    pub target: Target,
    #[serde(default = "default_port")]
    pub service_port: i64,
}

fn default_port() -> i64 {
    8080
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    Postgres,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    pub engine: Engine,
    pub image: String,
    /// Provided by the platform (reached through a secret), not deployed.
    #[serde(default)]
    pub managed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Auth {
    StaticToken,
    Oidc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkPolicy {
    Open,
    DefaultDeny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Secrets {
    Generated,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Security {
    pub auth: Auth,
    pub tls: bool,
    #[serde(default = "default_policy")]
    pub network_policy: NetworkPolicy,
    pub secrets: Secrets,
}

fn default_policy() -> NetworkPolicy {
    NetworkPolicy::Open
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Logs {
    JsonStdout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Exporter {
    Otlp,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observability {
    pub logs: Logs,
    pub traces: Exporter,
    pub metrics: Exporter,
    /// Deploy a collector next to the service, with this image.
    pub collector_image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scaling {
    pub min_replicas: i64,
    pub max_replicas: i64,
    pub target_cpu_percent: Option<i64>,
    /// CPU reserved for each service replica, in thousandths of a core.
    pub cpu_millicores: Option<i64>,
    /// Memory reserved for each service replica (and its limit), in MiB.
    pub memory_mebibytes: Option<i64>,
}
