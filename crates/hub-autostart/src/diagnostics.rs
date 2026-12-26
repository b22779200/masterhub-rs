use hub_flow::AppConfig;
use hub_hal::{DeviceDescriptor, HidCapabilities, ModuleModel};
use hub_profiles::{ProfileImportInspector, RiskKind};
use hub_win32::CoexistenceStatus;
use serde::Serialize;

/// Facts for a bug report that the user can post in public.
///
/// Every field is a number, a yes or no, or a word written in this source code. Names,
/// paths, serial numbers and credentials have no place to go, whatever the input holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiagnosticReport {
    pub app: &'static str,
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    /// `None` when the devices could not be listed.
    pub modules: Option<Vec<ModuleSummary>>,
    pub official_software: OfficialSoftware,
    /// `None` when the configuration could not be loaded.
    pub config: Option<ConfigSummary>,
}

/// From the public fields of a [`DeviceDescriptor`], without the ones that hold a free text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModuleSummary {
    /// A model number that this program knows, or `unknown`.
    pub model: &'static str,
    /// The USB product number of an unknown model. All devices of one model share it.
    pub product_id: Option<u16>,
    pub simulated: bool,
    pub capabilities: HidCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OfficialSoftware {
    pub running: bool,
    pub programs: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ConfigSummary {
    pub schema_version: u32,
    pub profiles: usize,
    /// Profiles that become active with a certain program. Which one is left out.
    pub profiles_for_programs: usize,
    pub bindings: usize,
    /// Keys that play a sequence of actions.
    pub sequences: usize,
    /// Keys from an import that the user has not allowed yet.
    pub awaiting_consent: usize,
    /// `None` when the configuration cannot be reviewed, for example with too many profiles.
    pub risks: Option<RiskSummary>,
}

/// The review of `hub-profiles`, reduced to numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct RiskSummary {
    pub everyday_keys: usize,
    /// Keys with at least one of the actions counted below.
    pub risky_keys: usize,
    /// Keys for a control that does not exist or is set twice.
    pub ignored_keys: usize,
    pub launch_program: usize,
    pub obs: usize,
    pub discord: usize,
    pub streamlabs: usize,
    pub twitch: usize,
    pub unknown_plugin: usize,
    pub unusual_address: usize,
    pub type_into_windows: usize,
    pub hands_on: usize,
}

impl DiagnosticReport {
    pub fn collect(
        devices: Option<&[DeviceDescriptor]>,
        coexistence: &CoexistenceStatus,
        config: Option<&AppConfig>,
    ) -> Self {
        Self {
            app: "masterhub-rs",
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            modules: devices.map(|devices| devices.iter().map(ModuleSummary::new).collect()),
            official_software: OfficialSoftware {
                running: coexistence.official_running,
                programs: coexistence.detected_processes.len(),
            },
            config: config.map(ConfigSummary::new),
        }
    }

    /// Ready to paste into a bug report.
    pub fn to_clean_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("numbers and fixed words are valid JSON")
    }
}

impl ModuleSummary {
    fn new(device: &DeviceDescriptor) -> Self {
        let (model, product_id) = match &device.model {
            ModuleModel::M0064 => ("M0064", None),
            ModuleModel::M4315 => ("M4315", None),
            ModuleModel::M003K => ("M003K", None),
            ModuleModel::M032LE => ("M032LE", None),
            ModuleModel::M131E => ("M131E", None),
            ModuleModel::M005S => ("M005S", None),
            ModuleModel::Unknown(code) => ("unknown", product_id(code)),
        };
        Self {
            model,
            product_id,
            simulated: device.simulated,
            capabilities: device.capabilities.clone(),
        }
    }
}

/// `hub-win32` names unknown models `PID_0ABC`. Anything else could be a text from a device.
fn product_id(code: &str) -> Option<u16> {
    let digits = code.strip_prefix("PID_")?;
    let is_plain = digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    is_plain.then(|| u16::from_str_radix(digits, 16).ok())?
}

impl ConfigSummary {
    fn new(config: &AppConfig) -> Self {
        let bindings = || config.profiles.iter().flat_map(|p| &p.bindings);
        let is_sequence = |action: &_| matches!(action, hub_flow::BindingAction::Sequence(_));
        Self {
            schema_version: config.schema_version,
            profiles: config.profiles.len(),
            profiles_for_programs: (config.profiles.iter())
                .filter(|p| p.match_process.is_some())
                .count(),
            bindings: bindings().count(),
            sequences: bindings().filter(|b| is_sequence(&b.action)).count(),
            awaiting_consent: bindings()
                .filter(|b| b.awaiting_import_consent || b.action.awaiting_import_consent())
                .count(),
            risks: RiskSummary::new(config),
        }
    }
}

impl RiskSummary {
    /// Uses the review for imports, so that both always agree on what is risky.
    fn new(config: &AppConfig) -> Option<Self> {
        let json = serde_json::to_string(config).ok()?;
        let review = ProfileImportInspector::with_max_bytes(json.len())
            .inspect(&json)
            .ok()?;
        let review = review.report();
        let mut summary = Self {
            everyday_keys: review.safe_everyday_count,
            risky_keys: review.requires_consent_items.len(),
            ignored_keys: review.ignored_items.len(),
            ..Self::default()
        };
        let risks = review.requires_consent_items.iter().flat_map(|k| &k.risks);
        for risk in risks {
            *match risk.kind {
                RiskKind::LaunchProgram => &mut summary.launch_program,
                RiskKind::Obs => &mut summary.obs,
                RiskKind::Discord => &mut summary.discord,
                RiskKind::Streamlabs => &mut summary.streamlabs,
                RiskKind::Twitch => &mut summary.twitch,
                RiskKind::UnknownPlugin => &mut summary.unknown_plugin,
                RiskKind::UnusualAddress => &mut summary.unusual_address,
                RiskKind::TypeIntoWindows => &mut summary.type_into_windows,
                RiskKind::HandsOn => &mut summary.hands_on,
            } += 1;
        }
        Some(summary)
    }
}
