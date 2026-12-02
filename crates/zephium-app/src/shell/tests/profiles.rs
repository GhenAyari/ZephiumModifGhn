use super::*;
use zephium_core::profiles::{ProfileAvatar, ProfileAvatarStyle};

fn browsed() -> (Shell, Arc<FakeEngine>, Screen, Arc<FakeStore>) {
    let store = Arc::new(FakeStore::default());
    let (mut shell, engine, screen) = setup_with(store.clone());
    shell.handle(Command::Bootstrap);
    (shell, engine, screen, store)
}

fn window_profile(shell: &Shell) -> ProfileId {
    shell.windows.focused().unwrap().profile
}

fn symbol(color: u8, symbol: u8) -> ProfileAvatar {
    ProfileAvatar {
        style: ProfileAvatarStyle::Symbol,
        color,
        symbol,
        revision: 0,
    }
}

fn create(shell: &mut Shell, name: &str) -> ProfileId {
    let before: Vec<_> = shell.profiles.iter().map(|profile| profile.id).collect();
    let created = shell.handle_operation(Command::CreateProfile {
        name: name.into(),
        avatar: symbol(2, 5),
        photo: None,
        switch: false,
    });
    assert_eq!(created.outcome, OperationOutcome::Applied);
    shell
        .profiles
        .iter()
        .map(|profile| profile.id)
        .find(|id| !before.contains(id))
        .expect("a new profile")
}

#[test]
fn a_created_profile_is_named_registered_and_drawn() {
    let (mut shell, _engine, _screen, store) = browsed();
    let work = create(&mut shell, "  Work \n");

    let profile = shell.profiles.get(work).unwrap();
    assert_eq!(profile.name, "Work");
    assert_eq!(profile.kind, ProfileKind::Named);
    assert!(shell.spaces.first_for(work).is_some());
    assert!(shell.blocker.profiles.contains_key(&work));
    let saved = store.saved.lock().unwrap().clone().unwrap();
    assert!(saved.profiles.iter().any(|persisted| persisted.id == work));
    assert!(saved.spaces.iter().any(|space| space.profile == work));
    assert_eq!(
        store
            .avatars
            .lock()
            .unwrap()
            .last()
            .map(|(id, avatar, _)| (*id, *avatar)),
        Some((
            work,
            ProfileAvatar {
                revision: 1,
                ..symbol(2, 5)
            }
        ))
    );
    let view = shell.profiles_view().unwrap();
    assert_eq!(view.profiles.len(), 2);
    assert_eq!(
        view.current.as_deref(),
        Some(&*window_profile(&shell).to_string())
    );
    assert_eq!(view.profiles[1].name, "Work");
    assert_eq!(view.profiles[1].avatar.symbol, 5);

    for (name, avatar, photo) in [
        (" ", symbol(0, 0), None),
        ("Bad colour", symbol(10, 0), None),
        ("Bad symbol", symbol(0, 16), None),
        (
            "Photo without bytes",
            ProfileAvatar {
                style: ProfileAvatarStyle::Photo,
                ..symbol(0, 0)
            },
            None,
        ),
        (
            "Bytes without photo",
            symbol(0, 0),
            Some(Arc::new(vec![1; 8])),
        ),
    ] {
        let refused = shell.handle_operation(Command::CreateProfile {
            name: name.into(),
            avatar,
            photo,
            switch: true,
        });
        assert_eq!(refused.outcome, OperationOutcome::Rejected, "{name}");
    }
    assert_eq!(shell.profiles.iter().count(), 2);
}

#[test]
fn switching_shows_the_other_profile_and_returns_to_where_it_left() {
    let (mut shell, engine, screen, store) = browsed();
    let personal = window_profile(&shell);
    let first = active_id(&screen);
    navigate_and_commit(&mut shell, first, "personal.example");
    let work = create(&mut shell, "Work");

    let switched = shell.handle_operation(Command::SwitchProfile(work));
    assert_ne!(switched.outcome, OperationOutcome::Rejected);
    assert_eq!(window_profile(&shell), work);
    let opened = active_id(&screen);
    assert_ne!(opened, first);
    assert_eq!(shell.profile_of_item(opened), Some(work));
    assert!(matches!(
        shell.partition_of(opened),
        Partition::Persistent(owner) if owner == work
    ));
    assert!(!engine.calls().contains(&format!("close {first}")));
    assert!(shell.items.tab(first).unwrap().has_view());
    assert_eq!(last(&screen).profile.unwrap().id, work.to_string());
    shell.persist();
    let saved = store.saved.lock().unwrap().clone().unwrap();
    let active_space = saved.active_space.unwrap();
    assert!(saved
        .spaces
        .iter()
        .any(|space| space.id == active_space && space.profile == work));

    let again = shell.handle_operation(Command::SwitchProfile(work));
    assert_eq!(again.outcome, OperationOutcome::NoOp);

    shell.handle_operation(Command::SwitchProfile(personal));
    assert_eq!(window_profile(&shell), personal);
    assert_eq!(active_id(&screen), first);
    assert!(shell.items.tab(first).unwrap().has_view());
    assert!(!engine.calls().contains(&format!("close {first}")));
    assert_eq!(
        engine
            .calls()
            .iter()
            .filter(|call| call.starts_with(&format!("create {first} ")))
            .count(),
        1
    );
    assert!(shell.filtered_session_for_profile_deletion(work).is_some());
}

#[test]
fn rapid_profile_switching_retains_live_views() {
    let (mut shell, engine, screen, _store) = browsed();
    let first_profile = window_profile(&shell);
    let first = active_id(&screen);
    navigate_and_commit(&mut shell, first, "first.example");
    let second_profile = create(&mut shell, "Second");
    let third_profile = create(&mut shell, "Third");
    shell.handle_operation(Command::SwitchProfile(second_profile));
    let second = active_id(&screen);
    navigate_and_commit(&mut shell, second, "second.example");
    shell.handle_operation(Command::SwitchProfile(third_profile));
    let third = active_id(&screen);
    navigate_and_commit(&mut shell, third, "third.example");

    for profile in [
        first_profile,
        second_profile,
        third_profile,
        second_profile,
        first_profile,
    ] {
        assert_ne!(
            shell
                .handle_operation(Command::SwitchProfile(profile))
                .outcome,
            OperationOutcome::Rejected
        );
    }
    assert_eq!(active_id(&screen), first);
    for id in [first, second, third] {
        assert!(shell.items.tab(id).unwrap().has_view());
        assert!(!engine.calls().contains(&format!("close {id}")));
    }
}

#[test]
fn keep_alive_is_scoped_bounded_and_released_on_close() {
    let (mut shell, _engine, screen, store) = browsed();
    let mut kept = Vec::new();
    for index in 0..super::super::view_lifecycle::KEEP_ALIVE_LIMIT {
        if index > 0 {
            assert_ne!(
                shell.handle_operation(Command::Open).outcome,
                OperationOutcome::Rejected
            );
        }
        let id = active_id(&screen);
        assert_eq!(
            shell
                .handle_operation(Command::SetTabKeepAlive { id, enabled: true })
                .outcome,
            OperationOutcome::Applied
        );
        kept.push(id);
    }
    shell.handle_operation(Command::Open);
    let extra = active_id(&screen);
    assert!(
        !last(&screen)
            .tabs
            .iter()
            .find(|tab| tab.id == extra.to_string())
            .unwrap()
            .keep_alive_available
    );
    let refused = shell.handle_operation(Command::SetTabKeepAlive {
        id: extra,
        enabled: true,
    });
    assert_eq!(refused.outcome, OperationOutcome::Rejected);
    assert_eq!(refused.reason, OperationReason::ItemLimitReached);
    assert!(!shell.items.tab(extra).unwrap().keep_alive);

    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: kept[0],
                enabled: true
            })
            .outcome,
        OperationOutcome::NoOp
    );
    assert_ne!(
        shell.handle_operation(Command::Close(kept[0])).outcome,
        OperationOutcome::Rejected
    );
    assert!(shell.items.tab(kept[0]).is_none());
    shell.handle_operation(Command::Activate(extra));
    assert!(
        last(&screen)
            .tabs
            .iter()
            .find(|tab| tab.id == extra.to_string())
            .unwrap()
            .keep_alive_available
    );
    navigate_and_commit(&mut shell, extra, "kept.example");
    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: extra,
                enabled: true
            })
            .outcome,
        OperationOutcome::Applied
    );
    let saved = store.saved.lock().unwrap().clone().unwrap();
    assert!(saved.items.iter().any(|item| item.id == extra));
    assert!(saved.keep_alive.contains(&extra));
}

#[test]
fn keep_alive_refuses_foreign_and_private_tabs() {
    let (mut shell, _engine, screen, _store) = browsed();
    let original = active_id(&screen);
    let other = create(&mut shell, "Other");
    shell.handle_operation(Command::SwitchProfile(other));
    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: original,
                enabled: true
            })
            .outcome,
        OperationOutcome::Rejected
    );
    shell.handle(Command::Run("window.newPrivate".into()));
    let private = active_id(&screen);
    assert!(
        !last(&screen)
            .tabs
            .iter()
            .find(|tab| tab.id == private.to_string())
            .unwrap()
            .keep_alive_available
    );
    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: private,
                enabled: true
            })
            .outcome,
        OperationOutcome::Rejected
    );
    assert!(!shell.items.tab(private).unwrap().keep_alive);
}

#[test]
fn explicit_cross_profile_activation_selects_exact_tab_and_keeps_other_commands_scoped() {
    let (mut shell, engine, screen, _store) = browsed();
    let personal = window_profile(&shell);
    let personal_tab = active_id(&screen);
    navigate_and_commit(&mut shell, personal_tab, "personal.example");
    let work = create(&mut shell, "Work");
    shell.handle_operation(Command::SwitchProfile(work));
    let work_tab = active_id(&screen);
    shell.handle_operation(Command::SwitchProfile(personal));
    let window = shell.windows.focused().unwrap().id;
    let revision = last(&screen).projection_revision;
    shell.windows.focused_mut().unwrap().splits =
        Some(zephium_core::split::Pane::leaf(personal_tab));

    assert_eq!(
        shell.handle_operation(Command::Activate(work_tab)).outcome,
        OperationOutcome::Rejected
    );
    let result = shell.handle_operation(Command::ActivateInProfile {
        window,
        expected_profile: personal,
        expected_revision: revision,
        profile: work,
        id: work_tab,
    });
    assert_ne!(result.outcome, OperationOutcome::Rejected);
    assert_eq!(window_profile(&shell), work);
    assert!(shell.windows.focused().unwrap().splits.is_none());
    assert_eq!(active_id(&screen), work_tab);
    assert!(shell.items.tab(personal_tab).unwrap().has_view());
    assert!(!engine.calls().contains(&format!("close {personal_tab}")));
    assert_eq!(shell.partition_of(work_tab), Partition::Persistent(work));
    assert_eq!(
        shell
            .handle_operation(Command::Activate(personal_tab))
            .outcome,
        OperationOutcome::Rejected
    );
    shell.handle_operation(Command::Open);
    assert_eq!(shell.profile_of_item(active_id(&screen)), Some(work));
}

#[test]
fn cross_profile_activation_uses_the_tabs_space_not_the_remembered_space() {
    let (mut shell, _engine, screen, _store) = browsed();
    let personal = window_profile(&shell);
    let work = create(&mut shell, "Work");
    shell.handle_operation(Command::SwitchProfile(work));
    let first_space = shell.windows.focused().unwrap().space;
    let created = shell.handle_operation(Command::Space(Box::new(crate::SpaceCommand::Create {
        name: "Other".into(),
        look: Default::default(),
    })));
    assert_ne!(created.outcome, OperationOutcome::Rejected);
    let target_space = shell.windows.focused().unwrap().space;
    let target_tab = active_id(&screen);
    assert_ne!(target_space, first_space);
    navigate_and_commit(&mut shell, target_tab, "work.example");
    shell.handle_operation(Command::Space(Box::new(crate::SpaceCommand::Switch(
        first_space,
    ))));
    shell.handle_operation(Command::SwitchProfile(personal));

    let result = shell.handle_operation(Command::ActivateInProfile {
        window: shell.windows.focused().unwrap().id,
        expected_profile: personal,
        expected_revision: last(&screen).projection_revision,
        profile: work,
        id: target_tab,
    });
    assert_ne!(result.outcome, OperationOutcome::Rejected);
    assert_eq!(shell.windows.focused().unwrap().space, target_space);
    assert_eq!(active_id(&screen), target_tab);
}

#[test]
fn projected_activation_can_select_another_space_of_the_current_profile() {
    let (mut shell, _engine, screen, _store) = browsed();
    let profile = window_profile(&shell);
    let first_space = shell.windows.focused().unwrap().space;
    shell.handle_operation(Command::Space(Box::new(crate::SpaceCommand::Create {
        name: "Other".into(),
        look: Default::default(),
    })));
    let target_space = shell.windows.focused().unwrap().space;
    let target_tab = active_id(&screen);
    navigate_and_commit(&mut shell, target_tab, "other.example");
    shell.handle_operation(Command::Space(Box::new(crate::SpaceCommand::Switch(
        first_space,
    ))));
    let result = shell.handle_operation(Command::ActivateInProfile {
        window: shell.windows.focused().unwrap().id,
        expected_profile: profile,
        expected_revision: last(&screen).projection_revision,
        profile,
        id: target_tab,
    });
    assert_ne!(result.outcome, OperationOutcome::Rejected);
    assert_eq!(shell.windows.focused().unwrap().space, target_space);
    assert_eq!(active_id(&screen), target_tab);
}

#[test]
fn cross_profile_activation_refuses_wrong_owner_window_and_stale_projection() {
    let (mut shell, _engine, screen, _store) = browsed();
    let personal = window_profile(&shell);
    let personal_tab = active_id(&screen);
    let work = create(&mut shell, "Work");
    shell.handle_operation(Command::SwitchProfile(work));
    let work_tab = active_id(&screen);
    shell.handle_operation(Command::SwitchProfile(personal));
    let window = shell.windows.focused().unwrap().id;
    let revision = last(&screen).projection_revision;
    for (candidate_window, candidate_profile, candidate_id, candidate_revision) in [
        (window + 1, work, work_tab, revision.as_str()),
        (window, personal, work_tab, revision.as_str()),
        (window, work, personal_tab, revision.as_str()),
        (window, work, ItemId::from(0), revision.as_str()),
        (window, work, work_tab, "00000000000000000000000000000000"),
    ] {
        let result = shell.handle_operation(Command::ActivateInProfile {
            window: candidate_window,
            expected_profile: personal,
            expected_revision: candidate_revision.into(),
            profile: candidate_profile,
            id: candidate_id,
        });
        assert_eq!(result.outcome, OperationOutcome::Rejected);
        assert_eq!(window_profile(&shell), personal);
        assert_eq!(active_id(&screen), personal_tab);
    }
    assert_eq!(
        shell
            .handle_operation(Command::ActivateInProfile {
                window,
                expected_profile: work,
                expected_revision: revision.clone(),
                profile: work,
                id: work_tab,
            })
            .outcome,
        OperationOutcome::Rejected
    );
    shell.handle(Command::Run("window.newPrivate".into()));
    assert_eq!(
        shell
            .handle_operation(Command::ActivateInProfile {
                window,
                expected_profile: personal,
                expected_revision: revision.clone(),
                profile: work,
                id: work_tab,
            })
            .outcome,
        OperationOutcome::Rejected
    );
    shell.handle_operation(Command::SwitchProfile(personal));
    shell.handle_operation(Command::SwitchProfile(work));
    shell.handle_operation(Command::SwitchProfile(personal));
    assert_eq!(
        shell
            .handle_operation(Command::ActivateInProfile {
                window,
                expected_profile: personal,
                expected_revision: revision,
                profile: work,
                id: work_tab,
            })
            .outcome,
        OperationOutcome::Rejected
    );
    shell.apply_profile_tombstone(work);
    assert!(last(&screen)
        .cross_profile
        .as_ref()
        .is_some_and(|sidebar| sidebar
            .profiles
            .iter()
            .all(|entry| entry.id != work.to_string())));
    let current_revision = last(&screen).projection_revision;
    assert_eq!(
        shell
            .handle_operation(Command::ActivateInProfile {
                window,
                expected_profile: personal,
                expected_revision: current_revision,
                profile: work,
                id: work_tab,
            })
            .outcome,
        OperationOutcome::Rejected
    );
}

#[test]
fn a_profile_tombstone_clears_only_that_profiles_destination_entries() {
    let destination = "https://start.example/";
    let (mut shell, _, screen, _) = browsed();
    shell.handle(Command::SetAppSetting {
        key: "tabs.new-page".into(),
        value: destination.into(),
    });
    shell.handle(Command::Open);
    let personal_tab = active_id(&screen);
    commit_url(&mut shell, personal_tab, destination);
    present_committed(&mut shell, personal_tab, destination);
    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: personal_tab,
                enabled: true
            })
            .outcome,
        OperationOutcome::Applied
    );
    let personal = window_profile(&shell);
    let work = create(&mut shell, "Work");
    shell.handle_operation(Command::SwitchProfile(work));
    let work_tab = active_id(&screen);
    assert_eq!(shell.profile_of_item(work_tab), Some(work));
    commit_url(&mut shell, work_tab, destination);
    present_committed(&mut shell, work_tab, destination);
    assert_eq!(
        shell
            .handle_operation(Command::SetTabKeepAlive {
                id: work_tab,
                enabled: true
            })
            .outcome,
        OperationOutcome::Applied
    );
    shell.handle_operation(Command::SwitchProfile(personal));
    assert_eq!(window_profile(&shell), personal);
    assert!(shell.new_tab_destinations.contains_key(&personal_tab));
    assert!(shell.new_tab_destinations.contains_key(&work_tab));

    shell.apply_profile_tombstone(work);

    assert!(shell.items.tab(work_tab).is_none());
    assert!(shell.items.tab(personal_tab).unwrap().keep_alive);
    assert!(!shell.new_tab_destinations.contains_key(&work_tab));
    assert_eq!(
        shell
            .new_tab_destinations
            .get(&personal_tab)
            .map(url::Url::as_str),
        Some(destination)
    );
}

#[test]
fn switching_from_a_private_window_leaves_private_first() {
    let (mut shell, _engine, screen, _store) = browsed();
    let personal = window_profile(&shell);
    let work = create(&mut shell, "Work");
    shell.handle(Command::Run("window.newPrivate".into()));
    assert!(shell.private_shown());
    assert!(last(&screen).cross_profile.is_none());
    assert!(shell.profiles_view().unwrap().private);
    assert_eq!(
        shell.profiles_view().unwrap().current,
        Some(personal.to_string())
    );

    shell.handle_operation(Command::SwitchProfile(work));
    assert!(!shell.private_shown());
    assert_eq!(window_profile(&shell), work);
    assert!(shell
        .profiles_view()
        .unwrap()
        .profiles
        .iter()
        .all(|entry| entry.kind != zephium_ipc::ProfileKindView::Incognito));
}

#[test]
fn any_profile_can_be_renamed_and_redrawn_with_a_photo() {
    let (mut shell, _engine, _screen, store) = browsed();
    let work = create(&mut shell, "Work");

    let renamed = shell.handle_operation(Command::RenameProfile {
        profile: work,
        name: "Studio".into(),
    });
    assert_eq!(renamed.outcome, OperationOutcome::Applied);
    assert_eq!(shell.profiles.get(work).unwrap().name, "Studio");
    let cleared = shell.handle_operation(Command::RenameProfile {
        profile: work,
        name: "\u{200f} ".into(),
    });
    assert_eq!(cleared.outcome, OperationOutcome::Rejected);

    let photo = Arc::new(vec![7_u8; 2048]);
    let drawn = shell.handle_operation(Command::SetProfileAvatar {
        profile: work,
        avatar: ProfileAvatar {
            style: ProfileAvatarStyle::Photo,
            ..symbol(0, 0)
        },
        photo: Some(photo.clone()),
    });
    assert_eq!(drawn.outcome, OperationOutcome::Applied);
    let avatar = shell.profile_avatar(work);
    assert_eq!(avatar.style, ProfileAvatarStyle::Photo);
    assert_eq!(avatar.revision, 2);
    let (reply, served) = std::sync::mpsc::sync_channel(1);
    shell.handle(Command::ProfileAvatarPhoto {
        profile: work,
        reply,
    });
    assert_eq!(served.recv().unwrap().as_ref(), Some(&*photo));

    let same = shell.handle_operation(Command::SetProfileAvatar {
        profile: work,
        avatar: symbol(4, 1),
        photo: None,
    });
    assert_eq!(same.outcome, OperationOutcome::Applied);
    let unchanged = shell.handle_operation(Command::SetProfileAvatar {
        profile: work,
        avatar: symbol(4, 1),
        photo: None,
    });
    assert_eq!(unchanged.outcome, OperationOutcome::NoOp);
    let (reply, served) = std::sync::mpsc::sync_channel(1);
    shell.handle(Command::ProfileAvatarPhoto {
        profile: work,
        reply,
    });
    assert_eq!(served.recv().unwrap(), None);
    assert_eq!(store.avatars.lock().unwrap().len(), 3);
}

#[test]
fn creating_from_the_sidebar_also_switches_to_the_new_profile() {
    let (mut shell, _engine, screen, _store) = browsed();
    let personal = window_profile(&shell);
    let created = shell.handle_operation(Command::CreateProfile {
        name: "School".into(),
        avatar: symbol(3, 9),
        photo: None,
        switch: true,
    });
    assert_ne!(created.outcome, OperationOutcome::Rejected);
    let school = window_profile(&shell);
    assert_ne!(school, personal);
    assert_eq!(shell.profiles.get(school).unwrap().name, "School");
    assert_eq!(shell.profile_of_item(active_id(&screen)), Some(school));
    assert_eq!(
        shell.profiles_view().unwrap().current,
        Some(school.to_string())
    );
}

#[test]
fn next_and_previous_profile_cycle_the_roster() {
    let (mut shell, _engine, _screen, _store) = browsed();
    let first = window_profile(&shell);
    shell.handle(Command::Run("profile.next".into()));
    assert_eq!(window_profile(&shell), first);
    let second = create(&mut shell, "Studio");
    let third = create(&mut shell, "School");
    shell.handle(Command::Run("profile.next".into()));
    assert_eq!(window_profile(&shell), second);
    shell.handle(Command::Run("profile.next".into()));
    assert_eq!(window_profile(&shell), third);
    shell.handle(Command::Run("profile.next".into()));
    assert_eq!(window_profile(&shell), first);
    shell.handle(Command::Run("profile.previous".into()));
    assert_eq!(window_profile(&shell), third);
    shell.handle(Command::Run("profile.previous".into()));
    assert_eq!(window_profile(&shell), second);
    shell.handle(Command::Run("profile.previous".into()));
    assert_eq!(window_profile(&shell), first);
}

#[test]
fn profile_steps_accumulate_while_browser_return_is_pending() {
    let (mut shell, _engine, chrome, screen) = setup_with_async_chrome();
    shell.handle(Command::Bootstrap);
    let first = window_profile(&shell);
    let second = create(&mut shell, "Studio");
    let third = create(&mut shell, "School");
    let page = active_id(&screen);
    shell.handle(Command::Navigate {
        id: page,
        input: "example.com".into(),
    });
    shell.handle(Command::Engine(EngineEvent::UrlChanged {
        id: page,
        url: "https://example.com/".into(),
    }));
    present_committed(&mut shell, page, "https://example.com/");
    shell.handle(Command::ShowBrowserPage(Some(crate::BrowserPage::Settings)));

    for target in [second, third] {
        let result = shell.handle_operation(Command::Run("profile.next".into()));
        assert_eq!(result.outcome, OperationOutcome::Deferred);
        assert_eq!(window_profile(&shell), first);
        assert!(matches!(
            shell.browser_after_return.as_deref(),
            Some(Command::SwitchProfile(queued)) if *queued == target
        ));
    }

    let (revision, _) = chrome.complete_browser_return(true);
    shell.browser_chrome_restored(revision, true);
    assert_eq!(window_profile(&shell), third);
    assert_eq!(shell.active_browser_page(), None);
    assert!(shell.browser_after_return.is_none());
}

#[test]
fn cross_profile_activation_awaits_internal_page_return_without_losing_target() {
    let (mut shell, _engine, chrome, screen) = setup_with_async_chrome();
    shell.handle(Command::Bootstrap);
    let personal = window_profile(&shell);
    let work = create(&mut shell, "Work");
    shell.handle_operation(Command::SwitchProfile(work));
    let work_tab = active_id(&screen);
    shell.handle_operation(Command::SwitchProfile(personal));
    shell.handle(Command::ShowBrowserPage(Some(crate::BrowserPage::Settings)));
    let window = shell.windows.focused().unwrap().id;
    let result = shell.handle_operation(Command::ActivateInProfile {
        window,
        expected_profile: personal,
        expected_revision: last(&screen).projection_revision,
        profile: work,
        id: work_tab,
    });
    assert_eq!(result.outcome, OperationOutcome::Deferred);
    assert_eq!(window_profile(&shell), personal);
    let (return_revision, _) = chrome.complete_browser_return(true);
    shell.browser_chrome_restored(return_revision, true);
    assert_eq!(window_profile(&shell), work);
    assert_eq!(active_id(&screen), work_tab);
}

#[test]
fn profile_steps_require_a_focused_window() {
    let (mut shell, _engine, _screen) = setup();
    for forward in [true, false] {
        let result = shell.operation_step_profile(forward);
        assert_eq!(result.outcome, OperationOutcome::Rejected);
        assert_eq!(result.reason, OperationReason::NoFocusedWindow);
    }
}

#[test]
fn profile_steps_reject_an_unrostered_current_profile() {
    let (mut shell, _engine, _screen, _store) = browsed();
    let current = window_profile(&shell);
    shell.profiles.remove(current).unwrap();
    for forward in [true, false] {
        let result = shell.operation_step_profile(forward);
        assert_eq!(result.outcome, OperationOutcome::Rejected);
        assert_eq!(result.reason, OperationReason::InvalidScope);
        assert_eq!(window_profile(&shell), current);
    }
}

#[test]
fn profile_steps_leave_private_without_cycling_through_incognito() {
    let (mut shell, _engine, _screen, _store) = browsed();
    let first = window_profile(&shell);
    let second = create(&mut shell, "Studio");
    shell.handle(Command::Run("window.newPrivate".into()));
    assert!(shell.private_shown());
    shell.handle(Command::Run("profile.next".into()));
    assert!(!shell.private_shown());
    assert_eq!(window_profile(&shell), second);
    shell.handle(Command::Run("profile.previous".into()));
    assert_eq!(window_profile(&shell), first);
}
