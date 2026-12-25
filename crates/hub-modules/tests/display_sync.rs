use hub_display::{
    render, AnimatedIcon, AnimationFrame, ByteOrder, ColorFormat, DisplayTarget, FitMode, LoopMode,
    SourceImage,
};
use hub_hal::{
    DeviceDescriptor, HalError, HidCapabilities, HidTransport, ModuleModel, VirtualHubTransport,
};
use hub_modules::display_sync::DISPLAY_REPORT_ID;
use hub_modules::{DisplaySyncOutcome, DisplaySyncPipeline, ModuleError, ReportChunker};

fn icon(colors: &[[u8; 3]]) -> AnimatedIcon {
    let target = DisplayTarget::new(20, 20, ColorFormat::Rgb565, ByteOrder::BigEndian).unwrap();
    AnimatedIcon::new(
        colors
            .iter()
            .map(|rgb| AnimationFrame {
                frame: render(
                    &SourceImage::from_rgb888(1, 1, rgb).unwrap(),
                    &target,
                    FitMode::Contain,
                    [0; 3],
                ),
                delay_ms: 100,
            })
            .collect(),
        LoopMode::Forever,
    )
    .unwrap()
}

fn report_count(outcome: DisplaySyncOutcome) -> usize {
    match outcome {
        DisplaySyncOutcome::Sent {
            reports_written, ..
        } => reports_written,
        DisplaySyncOutcome::SkippedUnchanged => panic!("expected full frame dispatch"),
    }
}

#[test]
fn synthetic_gif_decodes_scales_and_dispatches_both_frames() {
    // Original 1x1 red/green GIF fixture: two 100 ms frames, no external assets.
    let mut gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xff\x00\x00\x00\xff\x00".to_vec();
    for lzw in [0x44, 0x4c] {
        gif.extend_from_slice(
            b"\x21\xf9\x04\x00\x0a\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02",
        );
        gif.extend_from_slice(&[lzw, 0x01, 0x00]);
    }
    gif.push(0x3b);
    let target = DisplayTarget::new(20, 20, ColorFormat::Rgb565, ByteOrder::BigEndian).unwrap();
    let animated = hub_display::render_icon(&gif, &target, FitMode::Contain, [0; 3]).unwrap();
    assert_eq!(animated.frames().len(), 2);
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        let mut transport = VirtualHubTransport::full_six_module_kit();
        let mut pipeline = DisplaySyncPipeline::new();
        pipeline.bind_icon(id, &model, 0, animated.clone()).unwrap();
        let first = pipeline
            .sync_frame(&mut transport, id, &model, 0, 0, 64)
            .unwrap();
        let second = pipeline
            .sync_frame(&mut transport, id, &model, 0, 100, 64)
            .unwrap();
        match (first, second) {
            (
                DisplaySyncOutcome::Sent { frame_key: a, .. },
                DisplaySyncOutcome::Sent { frame_key: b, .. },
            ) => assert_ne!(a, b),
            _ => panic!("both decoded GIF frames must be sent"),
        }
    }
}

#[test]
fn static_frames_roundtrip_at_dynamic_limits_and_skip_without_usb_traffic() {
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        for limit in [64, 320] {
            let mut transport = VirtualHubTransport::full_six_module_kit();
            let mut pipeline = DisplaySyncPipeline::new();
            let image = icon(&[[255, 0, 0]]);
            let pixels = image.frames()[0].frame.bytes().to_vec();
            pipeline.bind_icon(id, &model, 0, image).unwrap();
            let count = report_count(
                pipeline
                    .sync_frame(&mut transport, id, &model, 0, 0, limit)
                    .unwrap(),
            );
            assert_eq!(
                count,
                (12 + pixels.len()).div_ceil(limit - ReportChunker::HEADER_BYTES)
            );
            assert!(count > 1);
            let reports = transport.sent_outputs(id);
            assert_eq!(reports.len(), count);
            assert!(reports.iter().all(|r| r.len() <= limit));
            let chunker = ReportChunker::new(
                &HidCapabilities {
                    output_report_bytes: limit,
                    input_report_bytes: 0,
                    feature_report_bytes: 0,
                    usage_page: 0,
                    usage: 0,
                },
                DISPLAY_REPORT_ID,
            )
            .unwrap();
            let payload = chunker.reassemble(reports).unwrap();
            assert_eq!(&payload[..12], &[1, 0, 20, 0, 0, 0, 20, 0, 0, 0, 0, 1]);
            assert_eq!(&payload[12..], pixels);
            for elapsed in [0, u64::MAX] {
                assert_eq!(
                    pipeline
                        .sync_frame(&mut transport, id, &model, 0, elapsed, limit)
                        .unwrap(),
                    DisplaySyncOutcome::SkippedUnchanged
                );
                assert_eq!(transport.sent_outputs(id).len(), count);
            }
        }
    }
}

#[test]
fn animation_uses_elapsed_time_boundaries_and_repeats() {
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        let mut transport = VirtualHubTransport::full_six_module_kit();
        let mut pipeline = DisplaySyncPipeline::new();
        pipeline
            .bind_icon(id, &model, 0, icon(&[[255, 0, 0], [0, 255, 0]]))
            .unwrap();
        let mut keys = Vec::new();
        for (elapsed, index) in [(0, 0), (100, 1), (200, 0)] {
            match pipeline
                .sync_frame(&mut transport, id, &model, 0, elapsed, 320)
                .unwrap()
            {
                DisplaySyncOutcome::Sent {
                    frame_key, tick, ..
                } => {
                    keys.push(frame_key);
                    assert_eq!(tick.index, index);
                    assert_eq!(tick.next_in_ms, Some(100));
                }
                _ => panic!("animation change must be dispatched"),
            }
            let before = transport.sent_outputs(id).len();
            assert_eq!(
                pipeline
                    .sync_frame(&mut transport, id, &model, 0, elapsed + 99, 320)
                    .unwrap(),
                DisplaySyncOutcome::SkippedUnchanged
            );
            assert_eq!(transport.sent_outputs(id).len(), before);
        }
        assert_ne!(keys[0], keys[1]);
        assert_eq!(keys[0], keys[2]);
    }
}

#[test]
fn disconnect_redraws_all_bound_slots_but_keeps_other_device_cache() {
    let mut transport = VirtualHubTransport::full_six_module_kit();
    let mut pipeline = DisplaySyncPipeline::new();
    let slots = [
        ("sim-m4315-0", ModuleModel::M4315, 0),
        ("sim-m4315-0", ModuleModel::M4315, 14),
        ("sim-m131e-0", ModuleModel::M131E, 0),
    ];
    for (id, model, slot) in &slots {
        pipeline
            .bind_icon(id, model, *slot, icon(&[[0, 0, 255]]))
            .unwrap();
        report_count(
            pipeline
                .sync_frame(&mut transport, id, model, *slot, 0, 64)
                .unwrap(),
        );
    }
    pipeline.on_device_disconnected("sim-m4315-0");
    // A fresh transport represents reconnection; bindings survive the disconnect.
    transport = VirtualHubTransport::full_six_module_kit();
    for (id, model, slot) in &slots[..2] {
        report_count(
            pipeline
                .sync_frame(&mut transport, id, model, *slot, 0, 64)
                .unwrap(),
        );
    }
    assert_eq!(
        pipeline
            .sync_frame(&mut transport, slots[2].0, &slots[2].1, 0, 0, 64)
            .unwrap(),
        DisplaySyncOutcome::SkippedUnchanged
    );
    assert!(transport.sent_outputs(slots[2].0).is_empty());
}

struct FailingTransport {
    inner: VirtualHubTransport,
    writes_before_failure: Option<usize>,
}

impl HidTransport for FailingTransport {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        self.inner.discover()
    }
    fn poll_input(&mut self, id: &str) -> Result<Option<Vec<u8>>, HalError> {
        self.inner.poll_input(id)
    }
    fn write_feature(&mut self, id: &str, payload: &[u8]) -> Result<(), HalError> {
        self.inner.write_feature(id, payload)
    }
    fn write_output(&mut self, id: &str, payload: &[u8]) -> Result<(), HalError> {
        if let Some(remaining) = &mut self.writes_before_failure {
            if *remaining == 0 {
                return Err(HalError::Io(std::io::Error::other("simulated disconnect")));
            }
            *remaining -= 1;
        }
        self.inner.write_output(id, payload)
    }
}

#[test]
fn failed_first_middle_and_last_chunks_retry_from_zero_including_previous_frame() {
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        for failed_chunk in [0, 1, 15] {
            for retry_elapsed in [0, 100] {
                let mut transport = FailingTransport {
                    inner: VirtualHubTransport::full_six_module_kit(),
                    writes_before_failure: None,
                };
                let mut pipeline = DisplaySyncPipeline::new();
                pipeline
                    .bind_icon(id, &model, 0, icon(&[[255, 0, 0], [0, 255, 0]]))
                    .unwrap();
                let count = report_count(
                    pipeline
                        .sync_frame(&mut transport, id, &model, 0, 0, 64)
                        .unwrap(),
                );
                assert_eq!(count, 16);
                transport.writes_before_failure = Some(failed_chunk);
                let error = pipeline
                    .sync_frame(&mut transport, id, &model, 0, 100, 64)
                    .unwrap_err();
                assert!(
                    matches!(error, ModuleError::DisplayWrite { slot_index: 0, chunk_index, total_chunks: 16, source: HalError::Io(_) } if chunk_index == failed_chunk)
                );
                let before = transport.inner.sent_outputs(id).len();
                assert_eq!(before, count + failed_chunk);
                transport.writes_before_failure = None;
                assert_eq!(
                    report_count(
                        pipeline
                            .sync_frame(&mut transport, id, &model, 0, retry_elapsed, 64)
                            .unwrap()
                    ),
                    count
                );
                let resent = &transport.inner.sent_outputs(id)[before..];
                assert_eq!(resent.len(), count);
                assert_eq!(&resent[0][1..5], &[0; 4]);
                assert_eq!(
                    pipeline
                        .sync_frame(&mut transport, id, &model, 0, retry_elapsed, 64)
                        .unwrap(),
                    DisplaySyncOutcome::SkippedUnchanged
                );
            }
        }
    }
}

#[test]
fn invalid_requests_do_not_write_and_rebinding_and_unbinding_clear_slot_state() {
    let id = "sim-m4315-0";
    let model = ModuleModel::M4315;
    let mut transport = VirtualHubTransport::full_six_module_kit();
    let mut pipeline = DisplaySyncPipeline::new();
    assert!(matches!(
        pipeline.sync_frame(&mut transport, id, &model, 0, 0, 64),
        Err(ModuleError::DisplayIconNotBound { .. })
    ));
    assert!(pipeline.bind_icon(id, &model, 15, icon(&[[0; 3]])).is_err());
    pipeline.bind_icon(id, &model, 0, icon(&[[0; 3]])).unwrap();
    assert!(matches!(
        pipeline.bind_icon(id, &ModuleModel::M131E, 0, icon(&[[0; 3]])),
        Err(ModuleError::DisplayModelMismatch { .. })
    ));
    assert!(matches!(
        pipeline.sync_frame(&mut transport, id, &ModuleModel::M131E, 0, 0, 64),
        Err(ModuleError::DisplayModelMismatch { .. })
    ));
    assert!(pipeline
        .sync_frame(
            &mut transport,
            id,
            &model,
            0,
            0,
            ReportChunker::HEADER_BYTES
        )
        .is_err());
    assert!(transport.sent_outputs(id).is_empty());
    report_count(
        pipeline
            .sync_frame(&mut transport, id, &model, 0, 0, 64)
            .unwrap(),
    );
    pipeline.bind_icon(id, &model, 0, icon(&[[0; 3]])).unwrap();
    report_count(
        pipeline
            .sync_frame(&mut transport, id, &model, 0, 0, 64)
            .unwrap(),
    );
    pipeline.unbind_icon(id, 0);
    assert!(matches!(
        pipeline.sync_frame(&mut transport, id, &model, 0, 0, 64),
        Err(ModuleError::DisplayIconNotBound { .. })
    ));
    pipeline.on_device_disconnected("unbound-logical-device");
}
