use super::*;

fn folder(id: ItemId, parent: Option<ItemId>, placement: Placement, name: &str) -> PersistedItem {
    PersistedItem {
        id,
        parent,
        placement,
        kind: PersistedKind::Folder { name: name.into() },
    }
}

fn tab(id: ItemId, parent: Option<ItemId>, placement: Placement, host: &str) -> PersistedItem {
    PersistedItem {
        id,
        parent,
        placement,
        kind: PersistedKind::Tab {
            url: format!("https://{host}/"),
            title: host.into(),
            zoom: 1.0,
            last_active_ms: None,
        },
    }
}

#[test]
fn items_projection_is_one_ordered_authoritative_focused_sidebar_snapshot() {
    let profile = ProfileId::from(41_001);
    let foreign_profile = ProfileId::from(41_002);
    let third_profile = ProfileId::from(41_003);
    let space = SpaceId::from(42_001);
    let sibling_space = SpaceId::from(42_002);
    let foreign_space = SpaceId::from(42_003);
    let third_space = SpaceId::from(42_004);

    let favorite_folder = ItemId::from(43_001);
    let favorite_child = ItemId::from(43_002);
    let favorite_root = ItemId::from(43_003);
    let pinned_folder = ItemId::from(43_004);
    let pinned_child = ItemId::from(43_005);
    let today_root = ItemId::from(43_006);
    let today_folder = ItemId::from(43_007);
    let today_child = ItemId::from(43_008);
    let sibling_tab = ItemId::from(43_009);
    let foreign_tab = ItemId::from(43_010);
    let third_tab = ItemId::from(43_011);

    let favorites = Placement::Favorites { space };
    let pinned = Placement::Space {
        space,
        section: SpaceSection::Pinned,
    };
    let today = Placement::Space {
        space,
        section: SpaceSection::Today,
    };
    let store = Arc::new(FakeStore {
        saved: Mutex::new(Some(SessionState {
            profiles: vec![
                PersistedProfile {
                    id: profile,
                    name: "Personal".into(),
                    kind: ProfileKind::Default,
                },
                PersistedProfile {
                    id: foreign_profile,
                    name: "Foreign".into(),
                    kind: ProfileKind::Named,
                },
                PersistedProfile {
                    id: third_profile,
                    name: "Third".into(),
                    kind: ProfileKind::Named,
                },
            ],
            spaces: vec![
                PersistedSpace {
                    id: space,
                    profile,
                    name: "Main".into(),
                    look: Default::default(),
                },
                PersistedSpace {
                    id: sibling_space,
                    profile,
                    name: "Research".into(),
                    look: Default::default(),
                },
                PersistedSpace {
                    id: foreign_space,
                    profile: foreign_profile,
                    name: "Foreign".into(),
                    look: Default::default(),
                },
                PersistedSpace {
                    id: third_space,
                    profile: third_profile,
                    name: "Third".into(),
                    look: Default::default(),
                },
            ],
            items: vec![
                folder(favorite_folder, None, favorites, "Essentials"),
                tab(
                    favorite_child,
                    Some(favorite_folder),
                    favorites,
                    "favorite-child.example",
                ),
                tab(favorite_root, None, favorites, "favorite-root.example"),
                folder(pinned_folder, None, pinned, "Pinned folder"),
                tab(
                    pinned_child,
                    Some(pinned_folder),
                    pinned,
                    "pinned-child.example",
                ),
                tab(today_root, None, today, "today-root.example"),
                folder(today_folder, None, today, "Today folder"),
                tab(
                    today_child,
                    Some(today_folder),
                    today,
                    "today-child.example",
                ),
                tab(
                    sibling_tab,
                    None,
                    Placement::Space {
                        space: sibling_space,
                        section: SpaceSection::Today,
                    },
                    "sibling.example",
                ),
                tab(
                    foreign_tab,
                    None,
                    Placement::Favorites {
                        space: foreign_space,
                    },
                    "foreign.example",
                ),
                tab(
                    third_tab,
                    None,
                    Placement::Space {
                        space: third_space,
                        section: SpaceSection::Today,
                    },
                    "foreign.example",
                ),
            ],
            active_space: Some(space),
            active_item: Some(today_root),
            splits: Some(Pane::Branch {
                axis: Axis::Row,
                ratio: 0.5,
                a: Box::new(Pane::Leaf(pinned_child)),
                b: Box::new(Pane::Leaf(today_root)),
            }),
            recently_closed: Vec::new(),
            keep_alive: Vec::new(),
        })),
        ..Default::default()
    });

    store
        .settings
        .lock()
        .unwrap()
        .insert("tabs.startup".into(), "continue".into());

    let (mut shell, engine, screen) = setup_with(store);
    shell.handle(Command::Bootstrap);
    let state = last(&screen);

    assert_eq!(
        state.profile,
        Some(ProfileView {
            id: profile.to_string(),
            name: "Personal".into(),
            kind: ProfileKindView::Default,
        })
    );
    assert_eq!(
        state
            .spaces
            .iter()
            .map(|view| (
                view.id.clone(),
                view.name.clone(),
                view.icon.clone(),
                view.theme.clone()
            ))
            .collect::<Vec<_>>(),
        vec![
            (space.to_string(), "Main".into(), None, None),
            (sibling_space.to_string(), "Research".into(), None, None),
        ]
    );
    assert_eq!(state.active_space_id, Some(space.to_string()));
    assert_eq!(state.active, Some(today_root.to_string()));

    assert_eq!(
        state.nodes,
        vec![
            SidebarNodeView {
                id: favorite_folder.to_string(),
                parent_id: None,
                section: SidebarSectionView::Favorites,
                kind: SidebarNodeKindView::Folder {
                    name: "Essentials".into(),
                },
            },
            SidebarNodeView {
                id: favorite_child.to_string(),
                parent_id: Some(favorite_folder.to_string()),
                section: SidebarSectionView::Favorites,
                kind: SidebarNodeKindView::Tab {
                    tab_id: favorite_child.to_string(),
                },
            },
            SidebarNodeView {
                id: favorite_root.to_string(),
                parent_id: None,
                section: SidebarSectionView::Favorites,
                kind: SidebarNodeKindView::Tab {
                    tab_id: favorite_root.to_string(),
                },
            },
            SidebarNodeView {
                id: pinned_folder.to_string(),
                parent_id: None,
                section: SidebarSectionView::Pinned,
                kind: SidebarNodeKindView::Folder {
                    name: "Pinned folder".into(),
                },
            },
            SidebarNodeView {
                id: pinned_child.to_string(),
                parent_id: Some(pinned_folder.to_string()),
                section: SidebarSectionView::Pinned,
                kind: SidebarNodeKindView::Tab {
                    tab_id: pinned_child.to_string(),
                },
            },
            SidebarNodeView {
                id: today_root.to_string(),
                parent_id: None,
                section: SidebarSectionView::Today,
                kind: SidebarNodeKindView::Tab {
                    tab_id: today_root.to_string(),
                },
            },
            SidebarNodeView {
                id: today_folder.to_string(),
                parent_id: None,
                section: SidebarSectionView::Today,
                kind: SidebarNodeKindView::Folder {
                    name: "Today folder".into(),
                },
            },
            SidebarNodeView {
                id: today_child.to_string(),
                parent_id: Some(today_folder.to_string()),
                section: SidebarSectionView::Today,
                kind: SidebarNodeKindView::Tab {
                    tab_id: today_child.to_string(),
                },
            },
        ]
    );
    assert_eq!(
        state
            .tabs
            .iter()
            .map(|tab| tab.id.clone())
            .collect::<Vec<_>>(),
        vec![
            favorite_child.to_string(),
            favorite_root.to_string(),
            pinned_child.to_string(),
            today_root.to_string(),
            today_child.to_string(),
        ]
    );
    assert_eq!(
        state.split_group,
        Some(SplitGroupView {
            members: vec![pinned_child.to_string(), today_root.to_string()],
        })
    );
    assert!(state.nodes.iter().all(|node| {
        if let SidebarNodeKindView::Tab { tab_id } = &node.kind {
            state.tabs.iter().any(|tab| tab.id == *tab_id)
        } else {
            true
        }
    }));

    let cross = state
        .cross_profile
        .expect("regular main window has cross-profile sidebar");
    assert_eq!(
        cross.window_id,
        shell.windows.focused().unwrap().id.to_string()
    );
    assert_eq!(cross.profiles.len(), 3);
    assert_eq!(cross.profiles[0].spaces.len(), 2);
    assert_eq!(
        cross.profiles[1].spaces[0].nodes[0].id,
        foreign_tab.to_string()
    );
    assert_eq!(
        cross.profiles[2].spaces[0].nodes[0].id,
        third_tab.to_string()
    );
    for group in &cross.profiles {
        for space in &group.spaces {
            for node in &space.nodes {
                if let CrossProfileSidebarNodeKindView::Tab {
                    profile_id,
                    space_id,
                    ..
                } = &node.kind
                {
                    assert_eq!(profile_id, &group.id);
                    assert_eq!(space_id, &space.id);
                }
            }
        }
    }
    let json = serde_json::to_string(&cross).unwrap();
    assert!(!json.contains("https://"));
    assert!(!json.contains("cookie"));
    let calls = engine.calls();
    shell.project_items();
    assert_eq!(
        engine.calls(),
        calls,
        "sidebar projection does not create views"
    );
    assert!(shell.items.set_title(foreign_tab, "Updated title".into()));
    shell.project_tab(foreign_tab);
    let changed = last(&screen);
    assert_ne!(changed.projection_revision, state.projection_revision);
    let foreign = &changed.cross_profile.unwrap().profiles[1].spaces[0].nodes[0];
    assert!(matches!(
        &foreign.kind,
        CrossProfileSidebarNodeKindView::Tab { title, .. } if title == "Updated title"
    ));
    assert!(changed
        .tabs
        .iter()
        .all(|tab| tab.id != foreign_tab.to_string()));
}
