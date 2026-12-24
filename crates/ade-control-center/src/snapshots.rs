//! Renders real frames offscreen on the GPU.

use crate::app::{spec, LocalState, Model};
use crate::data::Shared;
use crate::stress::{stress_local, stress_shared};
use crate::testkit::{healthy, make_missing, one_gap};
use rune::tooling::HeadlessStepperConfig;
use std::path::Path;

fn shot(
    dir: &Path,
    name: &str,
    shared: Shared,
    local: LocalState,
    size: (f32, f32),
    dark: bool,
    scale: f32,
) {
    let model = Model::detached(shared, local);
    let config = HeadlessStepperConfig {
        size: Some(size),
        scale,
        dark,
        ..Default::default()
    };
    let mut stepper = rune::AppSpec {
        setup: None,
        ..spec()
    }
    .with_state(model)
    .headless_stepper(config)
    .expect("a GPU");
    stepper.step_frames(90).expect("frames");
    let frame = stepper.read_rgba_buffer().expect("pixels");
    let png = rune::encode_png_rgba8(frame.width, frame.height, &frame.bytes).expect("png");
    std::fs::write(dir.join(format!("{name}.png")), png).expect("write");
}

/// `SHOTS=<dir> cargo test -p ade-control-center shots -- --ignored`
#[test]
#[ignore = "writes screenshots"]
fn shots() {
    let dir = std::env::var("SHOTS").expect("SHOTS=<dir>");
    let dir = Path::new(&dir);
    for dark in [true, false] {
        let theme = if dark { "dark" } else { "light" };
        let default = LocalState::default;
        shot(
            dir,
            &format!("overview_{theme}"),
            one_gap("overview"),
            default(),
            (1100.0, 740.0),
            dark,
            2.0,
        );
        shot(
            dir,
            &format!("group_{theme}"),
            one_gap("secret-scanning"),
            default(),
            (1100.0, 740.0),
            dark,
            2.0,
        );
        shot(
            dir,
            &format!("stress_group_{theme}"),
            stress_shared("coding-harness"),
            stress_local(),
            (860.0, 560.0),
            dark,
            2.0,
        );
        shot(
            dir,
            &format!("projects_{theme}"),
            stress_shared("projects"),
            stress_local(),
            (1100.0, 740.0),
            dark,
            2.0,
        );
        shot(
            dir,
            &format!("activity_{theme}"),
            stress_shared("activity"),
            stress_local(),
            (1100.0, 740.0),
            dark,
            2.0,
        );
        let mut bulk = healthy("overview");
        make_missing(&mut bulk, &["nono", "gitleaks", "ocean"]);
        let local = LocalState {
            bulk_selected: Some(crate::modals::default_selection(
                &ade_core::gui::verdict::bulk_install_candidates(&bulk.capabilities),
            )),
            ..default()
        };
        shot(
            dir,
            &format!("bulk_{theme}"),
            bulk,
            local,
            (1100.0, 740.0),
            dark,
            2.0,
        );
        let local = LocalState {
            confirm: Some((
                "trufflehog".into(),
                ade_core::gui::inventory::LifecycleAction::Uninstall,
            )),
            ..default()
        };
        shot(
            dir,
            &format!("confirm_{theme}"),
            one_gap("secret-scanning"),
            local,
            (1100.0, 740.0),
            dark,
            2.0,
        );
        let local = LocalState {
            gallery: Some(Default::default()),
            ..default()
        };
        shot(
            dir,
            &format!("gallery_{theme}"),
            one_gap("overview"),
            local,
            (1100.0, 3400.0),
            dark,
            1.0,
        );
    }
}
