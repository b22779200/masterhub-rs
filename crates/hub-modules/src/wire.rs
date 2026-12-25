//! Per-model decoding of the normalized frames, and the pickup of the five faders.
use crate::{ControlEvent, FaderPickupFilter, ModuleCodec, ModuleError, StandardModuleCodec};
use hub_hal::ModuleModel;
use serde::Deserialize;
use std::collections::HashMap;

/// Per-model normalized wire strategy. Unsupported physical layouts can be supplied
/// via `ModuleRegistry::register` without changing flow routing.
pub struct WireModuleCodec {
    standard: StandardModuleCodec,
}
impl WireModuleCodec {
    pub fn for_model(model: ModuleModel) -> Result<Self, ModuleError> {
        Ok(Self {
            standard: StandardModuleCodec::for_model(model)?,
        })
    }
}
impl ModuleCodec for WireModuleCodec {
    fn model(&self) -> ModuleModel {
        self.standard.model()
    }
    fn decode_input(
        &self,
        device_id: &str,
        report: &[u8],
    ) -> Result<Vec<ControlEvent>, ModuleError> {
        // Reject semantic events that do not exist on the selected physical module.
        let valid = matches!(
            (self.model(), report.first()),
            (ModuleModel::M4315, Some(1))
                | (ModuleModel::M003K | ModuleModel::M131E, Some(2 | 3))
                | (ModuleModel::M032LE, Some(4))
                | (ModuleModel::M005S, Some(5))
        );
        if !valid {
            return Err(malformed("event is not supported by this module"));
        }
        self.standard.decode_input(device_id, report)
    }
}

pub struct ModuleRegistry {
    codecs: HashMap<ModuleModel, Box<dyn ModuleCodec>>,
}
impl Default for ModuleRegistry {
    fn default() -> Self {
        let mut registry = Self {
            codecs: HashMap::new(),
        };
        for model in [
            ModuleModel::M0064,
            ModuleModel::M4315,
            ModuleModel::M003K,
            ModuleModel::M032LE,
            ModuleModel::M131E,
            ModuleModel::M005S,
        ] {
            // The six explicitly supported models always construct successfully.
            if let Ok(codec) = WireModuleCodec::for_model(model) {
                registry.register(Box::new(codec));
            }
        }
        registry
    }
}
impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, codec: Box<dyn ModuleCodec>) -> Option<Box<dyn ModuleCodec>> {
        self.codecs.insert(codec.model(), codec)
    }
    pub fn get(&self, model: &ModuleModel) -> Option<&dyn ModuleCodec> {
        self.codecs.get(model).map(Box::as_ref)
    }
    /// Atomically apply the optional `codec` field from the existing
    /// quirks.toml [[modules]] entries. Missing codec fields preserve current strategies.
    pub fn apply_quirks_toml(&mut self, input: &str) -> Result<(), ModuleError> {
        #[derive(Deserialize)]
        struct Config {
            #[serde(default)]
            modules: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            model: ModuleModel,
            codec: Option<String>,
        }
        let config: Config =
            toml::from_str(input).map_err(|_| malformed("invalid codec quirks TOML"))?;
        let mut replacements: Vec<Box<dyn ModuleCodec>> = Vec::new();
        for entry in config.modules {
            let Some(strategy) = entry.codec.as_deref() else {
                continue;
            };
            match strategy {
                "standard" => {
                    replacements.push(Box::new(StandardModuleCodec::for_model(entry.model)?))
                }
                "wire" => replacements.push(Box::new(WireModuleCodec::for_model(entry.model)?)),
                _ => return Err(malformed("unsupported codec strategy")),
            }
        }
        for codec in replacements {
            self.register(codec);
        }
        Ok(())
    }
}
fn malformed(message: &str) -> ModuleError {
    ModuleError::MalformedReport(message.into())
}

#[derive(Debug, Clone)]
pub struct MultiFaderPickupManager {
    filters: [FaderPickupFilter; 5],
}
impl MultiFaderPickupManager {
    pub fn new(targets: [u8; 5]) -> Self {
        Self {
            filters: targets.map(FaderPickupFilter::new),
        }
    }
    pub fn reset_all_targets(&mut self, targets: [u8; 5]) {
        for (filter, target) in self.filters.iter_mut().zip(targets) {
            filter.reset_target(target);
        }
    }
    pub fn update(&mut self, channel: usize, percent: u8) -> Result<Option<u8>, ModuleError> {
        self.filters
            .get_mut(channel)
            .map(|f| f.update(percent))
            .ok_or_else(|| malformed("fader channel must be 0..5"))
    }
    pub fn is_engaged(&self, channel: usize) -> bool {
        self.filters
            .get(channel)
            .is_some_and(FaderPickupFilter::is_engaged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_decodes_only_what_each_module_has() {
        let registry = ModuleRegistry::new();
        for (model, opcode, count) in [
            (ModuleModel::M4315, 1, 15),
            (ModuleModel::M003K, 2, 3),
            (ModuleModel::M032LE, 4, 2),
            (ModuleModel::M131E, 3, 1),
            (ModuleModel::M005S, 5, 5),
        ] {
            let codec = registry.get(&model).unwrap();
            assert_eq!(codec.model(), model);
            assert_eq!(
                codec
                    .decode_input("sim", &[opcode, count - 1, 1])
                    .unwrap()
                    .len(),
                1
            );
            assert!(codec.decode_input("sim", &[opcode, count, 1]).is_err());
        }
        assert!(registry
            .get(&ModuleModel::M0064)
            .unwrap()
            .decode_input("sim", &[1, 0, 1])
            .is_err());
        assert!(registry
            .get(&ModuleModel::Unknown("future".into()))
            .is_none());
    }
    #[test]
    fn quirks_switch_atomically_and_preserve_existing_config() {
        let mut registry = ModuleRegistry::new();
        registry
            .apply_quirks_toml(include_str!("../../../config/quirks.toml"))
            .unwrap();
        // Only the wire strategy rejects an event the module does not have.
        let strict = |registry: &ModuleRegistry| {
            let codec = registry.get(&ModuleModel::M005S).unwrap();
            codec.decode_input("sim", &[1, 0, 1]).is_err()
        };
        assert!(strict(&registry));
        registry
            .apply_quirks_toml("[[modules]]\nmodel = 'M005S'\ncodec = 'standard'")
            .unwrap();
        assert!(!strict(&registry));
        assert!(registry.apply_quirks_toml("[[modules]]\nmodel='M005S'\ncodec='wire'\n[[modules]]\nmodel='M0064'\ncodec='invalid'").is_err());
        assert!(!strict(&registry));
        registry
            .apply_quirks_toml("[[modules]]\nmodel='M005S'\ncodec='wire'")
            .unwrap();
        assert!(strict(&registry));
    }
    #[test]
    fn five_faders_pick_up_independently_and_reset() {
        let targets = [10, 30, 50, 70, 90];
        let mut manager = MultiFaderPickupManager::new(targets);
        for (channel, target) in targets.into_iter().enumerate() {
            assert_eq!(manager.update(channel, 0).unwrap(), None);
            assert_eq!(manager.update(channel, target).unwrap(), Some(target));
            assert!(manager.is_engaged(channel));
            for other in channel + 1..5 {
                assert!(!manager.is_engaged(other));
            }
        }
        manager.reset_all_targets([50; 5]);
        for (channel, old) in targets.into_iter().enumerate() {
            assert!(!manager.is_engaged(channel));
            if old != 50 {
                assert_eq!(manager.update(channel, old).unwrap(), None);
            }
            assert_eq!(manager.update(channel, 50).unwrap(), Some(50));
            assert_eq!(manager.update(channel, 50).unwrap(), None);
        }
        assert!(manager.update(5, 50).is_err());
    }
}
