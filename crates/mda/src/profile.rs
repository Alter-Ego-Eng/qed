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

    /// The profile as an instance of its metamodel (`model/self/profile.tuml`),
    /// defaults filled in: the second input of the lowering transformation.
    pub fn to_model(&self) -> qed_model::profile::Profile {
        use qed_model::profile as m;
        m::Profile {
            name: self.name.clone(),
            models: self.models.clone(),
            output: self.output.clone(),
            cartridges: self.cartridges.clone(),
            deployment: self.deployment.as_ref().map(|d| m::DeploymentSettings {
                target: match d.target {
                    Target::Compose => m::DeploymentTarget::Compose,
                    Target::Kubernetes => m::DeploymentTarget::Kubernetes,
                },
                service_port: d.service_port,
            }),
            database: self.database.as_ref().map(|d| m::DatabaseSettings {
                engine: match d.engine {
                    Engine::Postgres => m::Engine::Postgres,
                },
                image: d.image.clone(),
                managed: d.managed,
            }),
            security: self.security.as_ref().map(|s| m::SecuritySettings {
                authentication: match s.auth {
                    Auth::StaticToken => m::Authentication::StaticToken,
                    Auth::Oidc => m::Authentication::Oidc,
                },
                tls: s.tls,
                network_policy: match s.network_policy {
                    NetworkPolicy::Open => m::Policy::Open,
                    NetworkPolicy::DefaultDeny => m::Policy::DefaultDeny,
                },
                secrets: match s.secrets {
                    Secrets::Generated => m::SecretOrigin::Generated,
                    Secrets::External => m::SecretOrigin::External,
                },
            }),
            observability: self.observability.as_ref().map(|o| {
                let export = |e: Exporter| match e {
                    Exporter::Otlp => m::Export::Otlp,
                    Exporter::Off => m::Export::Off,
                };
                m::ObservabilitySettings {
                    logs: match o.logs {
                        Logs::JsonStdout => m::LogOutput::JsonStdout,
                    },
                    traces: export(o.traces),
                    metrics: export(o.metrics),
                    collector_image: o.collector_image.clone(),
                }
            }),
            scaling: self.scaling.as_ref().map(|s| m::ScalingSettings {
                min_replicas: s.min_replicas,
                max_replicas: s.max_replicas,
                target_cpu_percent: s.target_cpu_percent,
                cpu_millicores: s.cpu_millicores,
                memory_mebibytes: s.memory_mebibytes,
            }),
        }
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
