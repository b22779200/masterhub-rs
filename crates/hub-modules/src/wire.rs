//! Clean-room, configurable framing tools. Only LED target numbers are hardware-verified;
//! the default frame layout is a normalized protocol, not a firmware compatibility claim.
use crate::{
    ControlEvent, FaderPickupFilter, ModuleCodec, ModuleError, RenderCommand, StandardModuleCodec,
};
use hub_hal::{HidCapabilities, ModuleModel};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[repr(u8)]
pub enum LedTargetType {
    Base = 0,
    Fader = 1,
    Knob = 2,
}
impl LedTargetType {
    pub fn for_model(model: &ModuleModel) -> Option<Self> {
        match model {
            ModuleModel::M0064 => Some(Self::Base),
            ModuleModel::M005S => Some(Self::Fader),
            ModuleModel::M003K | ModuleModel::M131E => Some(Self::Knob),
            _ => None,
        }
    }
    /// Normalized RGB command: opcode, verified target type, RGB, brightness.
    pub fn encode_rgb(self, r: u8, g: u8, b: u8, brightness: u8) -> Vec<u8> {
        vec![0x10, self as u8, r, g, b, brightness]
    }
}

/// Per-model normalized wire strategy. Unsupported physical layouts can be supplied
/// via `ModuleRegistry::register` without changing flow routing.
pub struct WireModuleCodec {
    standard: StandardModuleCodec,
    led_target: Option<LedTargetType>,
}
impl WireModuleCodec {
    pub fn for_model(model: ModuleModel) -> Result<Self, ModuleError> {
        Ok(Self {
            led_target: LedTargetType::for_model(&model),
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
    fn encode_render(&self, command: &RenderCommand) -> Result<Vec<u8>, ModuleError> {
        match (command, self.led_target) {
            (
                RenderCommand::SetRgb {
                    r,
                    g,
                    b,
                    brightness,
                },
                Some(target),
            ) => Ok(target.encode_rgb(*r, *g, *b, *brightness)),
            _ => self.standard.encode_render(command),
        }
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
    /// Atomically apply optional `codec` and `led_target` fields from the existing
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
            led_target: Option<LedTargetType>,
        }
        let config: Config =
            toml::from_str(input).map_err(|_| malformed("invalid codec quirks TOML"))?;
        let mut replacements: Vec<Box<dyn ModuleCodec>> = Vec::new();
        for entry in config.modules {
            let Some(strategy) = entry.codec.as_deref() else {
                if entry.led_target.is_some() {
                    return Err(malformed("led_target requires codec = wire"));
                }
                continue;
            };
            match strategy {
                "standard" if entry.led_target.is_none() => {
                    replacements.push(Box::new(StandardModuleCodec::for_model(entry.model)?))
                }
                "wire" => {
                    let mut codec = WireModuleCodec::for_model(entry.model)?;
                    if entry.led_target.is_some() {
                        codec.led_target = entry.led_target;
                    }
                    replacements.push(Box::new(codec));
                }
                _ => return Err(malformed("unsupported codec strategy or LED override")),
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

/// Normalized frame header: report ID (u8), zero-based sequence (u32 LE),
/// frame count (u32 LE), payload length (u32 LE). Report ID is included in the limit.
/// Empty payloads emit one header. This framing must be confirmed/overridden for firmware.
#[derive(Debug, Clone)]
pub struct ReportChunker {
    report_bytes: usize,
    report_id: u8,
}
impl ReportChunker {
    pub const HEADER_BYTES: usize = 13;
    pub fn new(capabilities: &HidCapabilities, report_id: u8) -> Result<Self, ModuleError> {
        if capabilities.output_report_bytes <= Self::HEADER_BYTES {
            return Err(malformed("output report has no payload capacity"));
        }
        Ok(Self {
            report_bytes: capabilities.output_report_bytes,
            report_id,
        })
    }
    pub fn chunk(&self, payload: &[u8]) -> Result<Vec<Vec<u8>>, ModuleError> {
        let capacity = (self.report_bytes - Self::HEADER_BYTES).min(u32::MAX as usize);
        let count = payload.len().div_ceil(capacity).max(1);
        let count32 = u32::try_from(count).map_err(|_| malformed("too many report chunks"))?;
        let mut result = Vec::with_capacity(count);
        for sequence in 0..count {
            let start = sequence * capacity;
            let data = &payload[start..payload.len().min(start.saturating_add(capacity))];
            let mut report = vec![self.report_id];
            report.extend_from_slice(&(sequence as u32).to_le_bytes());
            report.extend_from_slice(&count32.to_le_bytes());
            report.extend_from_slice(&(data.len() as u32).to_le_bytes());
            report.extend_from_slice(data);
            result.push(report);
        }
        Ok(result)
    }
    /// Reassemble ordered reports; reject truncation, duplicates, missing chunks,
    /// mismatched report IDs/counts, and oversized reports. Zero padding is accepted.
    pub fn reassemble(&self, reports: &[Vec<u8>]) -> Result<Vec<u8>, ModuleError> {
        if reports.is_empty() {
            return Err(malformed("missing reports"));
        }
        let mut payload = Vec::new();
        for (sequence, report) in reports.iter().enumerate() {
            if report.len() < Self::HEADER_BYTES
                || report.len() > self.report_bytes
                || report[0] != self.report_id
            {
                return Err(malformed("invalid report boundary or ID"));
            }
            let number = |offset| {
                u32::from_le_bytes([
                    report[offset],
                    report[offset + 1],
                    report[offset + 2],
                    report[offset + 3],
                ]) as usize
            };
            let length = number(9);
            if number(1) != sequence
                || number(5) != reports.len()
                || length > report.len() - Self::HEADER_BYTES
                || report[Self::HEADER_BYTES + length..]
                    .iter()
                    .any(|b| *b != 0)
            {
                return Err(malformed("invalid report sequence or length"));
            }
            payload.extend_from_slice(&report[Self::HEADER_BYTES..Self::HEADER_BYTES + length]);
        }
        Ok(payload)
    }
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
    fn registry_and_led_mapping() {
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
        for (model, target) in [
            (ModuleModel::M0064, 0),
            (ModuleModel::M005S, 1),
            (ModuleModel::M003K, 2),
            (ModuleModel::M131E, 2),
        ] {
            assert_eq!(
                registry
                    .get(&model)
                    .unwrap()
                    .encode_render(&RenderCommand::SetRgb {
                        r: 1,
                        g: 2,
                        b: 3,
                        brightness: 4
                    })
                    .unwrap(),
                vec![0x10, target, 1, 2, 3, 4]
            );
        }
    }
    #[test]
    fn quirks_switch_atomically_and_preserve_existing_config() {
        let mut registry = ModuleRegistry::new();
        registry
            .apply_quirks_toml(include_str!("../../../config/quirks.toml"))
            .unwrap();
        registry
            .apply_quirks_toml("[[modules]]\nmodel = 'M005S'\ncodec = 'standard'")
            .unwrap();
        let cmd = RenderCommand::SetRgb {
            r: 1,
            g: 2,
            b: 3,
            brightness: 4,
        };
        assert_eq!(
            registry
                .get(&ModuleModel::M005S)
                .unwrap()
                .encode_render(&cmd)
                .unwrap()
                .len(),
            5
        );
        assert!(registry.apply_quirks_toml("[[modules]]\nmodel='M005S'\ncodec='wire'\n[[modules]]\nmodel='M0064'\ncodec='invalid'").is_err());
        assert_eq!(
            registry
                .get(&ModuleModel::M005S)
                .unwrap()
                .encode_render(&cmd)
                .unwrap()
                .len(),
            5
        );
        registry
            .apply_quirks_toml("[[modules]]\nmodel='M005S'\ncodec='wire'\nled_target='Knob'")
            .unwrap();
        assert_eq!(
            registry
                .get(&ModuleModel::M005S)
                .unwrap()
                .encode_render(&cmd)
                .unwrap()[1],
            2
        );
    }
    #[test]
    fn dynamic_chunk_boundaries_and_reassembly() {
        for limit in [14, 31, 64, 320, 1024] {
            let caps = HidCapabilities {
                input_report_bytes: 0,
                output_report_bytes: limit,
                feature_report_bytes: 0,
                usage_page: 0,
                usage: 0,
            };
            let chunker = ReportChunker::new(&caps, 7).unwrap();
            let capacity = limit - ReportChunker::HEADER_BYTES;
            for size in [
                0,
                1,
                capacity - 1,
                capacity,
                capacity + 1,
                capacity * 3,
                2048,
            ] {
                let data: Vec<u8> = (0..size).map(|n| n as u8).collect();
                let reports = chunker.chunk(&data).unwrap();
                assert!(reports.iter().all(|r| r.len() <= limit));
                assert_eq!(reports.len(), size.div_ceil(capacity).max(1));
                assert_eq!(chunker.reassemble(&reports).unwrap(), data);
                let mut padded = reports.clone();
                for report in &mut padded {
                    report.resize(limit, 0);
                }
                assert_eq!(chunker.reassemble(&padded).unwrap(), data);
                let mut broken = reports.clone();
                broken[0][1] = 1;
                assert!(chunker.reassemble(&broken).is_err());
            }
            assert!(chunker.reassemble(&[]).is_err());
            assert!(chunker.reassemble(&[vec![0; limit + 1]]).is_err());
        }
        assert!(ReportChunker::new(
            &HidCapabilities {
                input_report_bytes: 0,
                output_report_bytes: 13,
                feature_report_bytes: 0,
                usage_page: 0,
                usage: 0
            },
            0
        )
        .is_err());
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
