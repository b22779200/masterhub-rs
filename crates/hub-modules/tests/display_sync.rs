use hub_display::{
    render, AnimatedIcon, AnimationFrame, ByteOrder, ColorFormat, DisplayTarget, FitMode, LoopMode,
    SourceImage,
};
use hub_hal::{
    DeviceCommand, DeviceDescriptor, HalError, HidTransport, ModuleModel, VirtualHubTransport,
};
use hub_modules::{DisplaySyncOutcome, DisplaySyncPipeline, ModuleError};

fn target(model: &ModuleModel) -> DisplayTarget {
    let side = if *model == ModuleModel::M4315 {
        72
    } else {
        240
    };
    DisplayTarget::new(side, side, ColorFormat::Rgba8, ByteOrder::LittleEndian).unwrap()
}

fn icon(model: &ModuleModel, colors: &[[u8; 3]]) -> AnimatedIcon {
    let target = target(model);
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
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        let animated =
            hub_display::render_icon(&gif, &target(&model), FitMode::Contain, [0; 3]).unwrap();
        assert_eq!(animated.frames().len(), 2);
        let mut transport = VirtualHubTransport::full_six_module_kit();
        let mut pipeline = DisplaySyncPipeline::new();
        pipeline.bind_icon(id, &model, 0, animated).unwrap();
        let first = pipeline
            .sync_frame(&mut transport, id, &model, 0, 0)
            .unwrap();
        let second = pipeline
            .sync_frame(&mut transport, id, &model, 0, 100)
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
fn static_frames_are_sent_as_one_jpeg_and_skipped_without_traffic() {
    for (id, model, slot) in [
        ("sim-m4315-0", ModuleModel::M4315, 14),
        ("sim-m131e-0", ModuleModel::M131E, 0),
    ] {
        let mut transport = VirtualHubTransport::full_six_module_kit();
        let mut pipeline = DisplaySyncPipeline::new();
        let image = icon(&model, &[[255, 0, 0]]);
        pipeline.bind_icon(id, &model, slot, image).unwrap();
        let count = report_count(
            pipeline
                .sync_frame(&mut transport, id, &model, slot, 0)
                .unwrap(),
        );
        let [DeviceCommand::ShowImage { slot: sent, jpeg }] = transport.sent_commands(id) else {
            panic!("expected one picture");
        };
        assert_eq!(*sent, slot);
        assert_eq!(count, jpeg.len().div_ceil(312));
        for elapsed in [0, u64::MAX] {
            assert_eq!(
                pipeline
                    .sync_frame(&mut transport, id, &model, slot, elapsed)
                    .unwrap(),
                DisplaySyncOutcome::SkippedUnchanged
            );
            assert_eq!(transport.sent_commands(id).len(), 1);
        }
        // A picture in another size would not be shown, so it is not sent.
        let small = icon(&ModuleModel::M4315, &[[0; 3]]);
        let large = icon(&ModuleModel::M131E, &[[0; 3]]);
        let wrong = if model == ModuleModel::M4315 {
            large
        } else {
            small
        };
        pipeline.bind_icon(id, &model, slot, wrong).unwrap();
        let error = pipeline
            .sync_frame(&mut transport, id, &model, slot, 0)
            .unwrap_err();
        assert!(matches!(error, ModuleError::DisplaySize { .. }));
        assert_eq!(transport.sent_commands(id).len(), 1);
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
            .bind_icon(id, &model, 0, icon(&model, &[[255, 0, 0], [0, 255, 0]]))
            .unwrap();
        let mut keys = Vec::new();
        for (elapsed, index) in [(0, 0), (100, 1), (200, 0)] {
            match pipeline
                .sync_frame(&mut transport, id, &model, 0, elapsed)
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
            let before = transport.sent_commands(id).len();
            assert_eq!(
                pipeline
                    .sync_frame(&mut transport, id, &model, 0, elapsed + 99)
                    .unwrap(),
                DisplaySyncOutcome::SkippedUnchanged
            );
            assert_eq!(transport.sent_commands(id).len(), before);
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
            .bind_icon(id, model, *slot, icon(model, &[[0, 0, 255]]))
            .unwrap();
        report_count(
            pipeline
                .sync_frame(&mut transport, id, model, *slot, 0)
                .unwrap(),
        );
    }
    pipeline.on_device_disconnected("sim-m4315-0");
    // A fresh transport represents reconnection; bindings survive the disconnect.
    transport = VirtualHubTransport::full_six_module_kit();
    for (id, model, slot) in &slots[..2] {
        report_count(
            pipeline
                .sync_frame(&mut transport, id, model, *slot, 0)
                .unwrap(),
        );
    }
    assert_eq!(
        pipeline
            .sync_frame(&mut transport, slots[2].0, &slots[2].1, 0, 0)
            .unwrap(),
        DisplaySyncOutcome::SkippedUnchanged
    );
    assert!(transport.sent_commands(slots[2].0).is_empty());
}

struct FailingTransport {
    inner: VirtualHubTransport,
    fails: bool,
}

impl HidTransport for FailingTransport {
    fn discover(&self) -> Result<Vec<DeviceDescriptor>, HalError> {
        self.inner.discover()
    }
    fn poll_input(&mut self, id: &str) -> Result<Option<Vec<u8>>, HalError> {
        self.inner.poll_input(id)
    }
    fn send_command(&mut self, id: &str, command: &DeviceCommand) -> Result<(), HalError> {
        if self.fails {
            return Err(HalError::Io(std::io::Error::other("simulated disconnect")));
        }
        self.inner.send_command(id, command)
    }
}

#[test]
fn a_failed_picture_is_sent_again_including_the_previous_frame() {
    for (id, model) in [
        ("sim-m4315-0", ModuleModel::M4315),
        ("sim-m131e-0", ModuleModel::M131E),
    ] {
        for retry_elapsed in [0, 100] {
            let mut transport = FailingTransport {
                inner: VirtualHubTransport::full_six_module_kit(),
                fails: false,
            };
            let mut pipeline = DisplaySyncPipeline::new();
            pipeline
                .bind_icon(id, &model, 0, icon(&model, &[[255, 0, 0], [0, 255, 0]]))
                .unwrap();
            let mut sync = |transport: &mut FailingTransport, elapsed| {
                pipeline.sync_frame(transport, id, &model, 0, elapsed)
            };
            report_count(sync(&mut transport, 0).unwrap());
            transport.fails = true;
            let error = sync(&mut transport, 100).unwrap_err();
            assert!(matches!(
                error,
                ModuleError::DisplayWrite {
                    slot_index: 0,
                    source: HalError::Io(_)
                }
            ));
            transport.fails = false;
            report_count(sync(&mut transport, retry_elapsed).unwrap());
            assert_eq!(transport.inner.sent_commands(id).len(), 2);
            assert_eq!(
                sync(&mut transport, retry_elapsed).unwrap(),
                DisplaySyncOutcome::SkippedUnchanged
            );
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
        pipeline.sync_frame(&mut transport, id, &model, 0, 0),
        Err(ModuleError::DisplayIconNotBound { .. })
    ));
    assert!(pipeline
        .bind_icon(id, &model, 15, icon(&model, &[[0; 3]]))
        .is_err());
    pipeline
        .bind_icon(id, &model, 0, icon(&model, &[[0; 3]]))
        .unwrap();
    assert!(matches!(
        pipeline.bind_icon(id, &ModuleModel::M131E, 0, icon(&model, &[[0; 3]])),
        Err(ModuleError::DisplayModelMismatch { .. })
    ));
    assert!(matches!(
        pipeline.sync_frame(&mut transport, id, &ModuleModel::M131E, 0, 0),
        Err(ModuleError::DisplayModelMismatch { .. })
    ));
    assert!(transport.sent_commands(id).is_empty());
    report_count(
        pipeline
            .sync_frame(&mut transport, id, &model, 0, 0)
            .unwrap(),
    );
    pipeline
        .bind_icon(id, &model, 0, icon(&model, &[[0; 3]]))
        .unwrap();
    report_count(
        pipeline
            .sync_frame(&mut transport, id, &model, 0, 0)
            .unwrap(),
    );
    pipeline.unbind_icon(id, 0);
    assert!(matches!(
        pipeline.sync_frame(&mut transport, id, &model, 0, 0),
        Err(ModuleError::DisplayIconNotBound { .. })
    ));
    pipeline.on_device_disconnected("unbound-logical-device");
}
