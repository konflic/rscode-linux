use super::*;

#[gpui::test]
fn no_preference_schedules_a_check(cx: &mut gpui::TestAppContext) {
    for mode in ["default", "start", "manual", "none"] {
        let entity = cx.new(|_| UpdateService { state: State::Uninitialized, disabled: None, check_id: 0, version: Some("1.150.0.1+privacy2".into()) });
        entity.update(cx, |service, cx| service.reconfigure(mode, cx));
        cx.run_until_parked();
        entity.read_with(cx, |service, _| {
            assert_eq!(service.state().type_name(), if mode == "none" { "disabled" } else { "idle" });
        });
    }
}

#[gpui::test]
fn cancelling_the_prompt_leaves_the_package_untouched(cx: &mut gpui::TestAppContext) {
    let offered = Update { version: "v1.150.0.1+privacy3".into(), product_version: "1.150.0.1+privacy3".into(), timestamp: 0, url: String::new(), sha256hash: String::new() };
    let entity = cx.new(|_| UpdateService {
        state: State::AvailableForDownload { update: offered.clone() },
        disabled: Some(false),
        check_id: 0,
        version: Some("1.150.0.1+privacy2".into()),
    });
    entity.update(cx, |service, cx| {
        service.confirm_update(offered, false, cx);
        assert_eq!(service.state().type_name(), "idle");
        assert_eq!(service.version.as_deref(), Some("1.150.0.1+privacy2"));
    });
}

#[gpui::test]
fn changing_preferences_during_install_keeps_the_transaction_exclusive(cx: &mut gpui::TestAppContext) {
    for success in [false, true] {
        let update = Update { version: "v1.150.0.1+privacy4".into(), product_version: "1.150.0.1+privacy4".into(), timestamp: 0, url: String::new(), sha256hash: String::new() };
        let entity = cx.new(|_| UpdateService {
            state: State::Downloading { update: update.clone(), explicit: true, downloaded_bytes: 0, total_bytes: None, started_at: std::time::Instant::now() },
            disabled: Some(false),
            check_id: 0,
            version: Some("1.150.0.1+privacy3".into()),
        });
        entity.update(cx, |service, cx| {
            for mode in ["none", "manual", "none"] {
                service.reconfigure(mode, cx);
                assert!(matches!(service.state(), State::Downloading { .. }));
            }
            if success {
                service.finish_install(Ok(update), cx);
                service.reconfigure("manual", cx);
                assert_eq!(service.state(), &State::Disabled(DisablementReason::RestartRequired));
                assert_eq!(service.version.as_deref(), Some("1.150.0.1+privacy4"));
            } else {
                service.finish_install(Err(anyhow::anyhow!("canceled")), cx);
                assert_eq!(service.state(), &State::Disabled(DisablementReason::ManuallyDisabled));
                service.reconfigure("manual", cx);
                assert!(matches!(service.state(), State::Idle { .. }));
            }
        });
    }
}
