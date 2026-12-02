import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ItemsState, TabView } from "$shared/ipc/bindings";
import { spaceFixture } from "$shared/testing/fixtures";

const harness = vi.hoisted(() => {
  const order: string[] = [];
  const listeners: {
    restore?: (event: { payload: ItemsState }) => void;
    items?: (event: { payload: ItemsState }) => void;
    tab?: (event: { payload: TabView }) => void;
    presentation?: (event: { payload: { tab: TabView; active: string | null } }) => void;
  } = {};
  const stops = [vi.fn(), vi.fn(), vi.fn(), vi.fn()];

  return {
    order,
    listeners,
    stops,
    flushSync: vi.fn((callback: () => void) => callback()),
    tabsBootstrap: vi.fn(async () => {
      order.push("bootstrap");
    }),
    tabsActivateInProfile: vi.fn(async (..._args: [string, string, string, string, string]) => ({
      accepted: true,
      operation_id: null,
    })),
    settingGet: vi.fn(async () => null as string | null),
    settingSet: vi.fn(async () => ({ accepted: true, operation_id: null })),
    settle: vi.fn(async (admission: Promise<unknown>) => {
      await admission;
      return { outcome: "applied" };
    }),
  };
});

vi.mock("svelte", () => ({ flushSync: harness.flushSync }));
vi.mock("$domain/operations", () => ({ settle: harness.settle }));
vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    tabsBootstrap: harness.tabsBootstrap,
    settingGet: harness.settingGet,
    settingSet: harness.settingSet,
    tabsOpen: vi.fn(),
    tabsActivate: vi.fn(),
    tabsActivateInProfile: harness.tabsActivateInProfile,
    tabsClose: vi.fn(),
    tabsNavigate: vi.fn(),
    tabsReload: vi.fn(),
    tabsBack: vi.fn(),
    tabsForward: vi.fn(),
    tabsSplit: vi.fn(),
    tabsUnsplit: vi.fn(),
    sidebarSetHidden: async () => {},
    sidebarPeek: async () => {},
    sidebarSetWidth: vi.fn(),
    tabDragOver: vi.fn(),
    tabDrop: vi.fn(),
    tabMenuPopup: vi.fn(),
  });
});
vi.mock("$shared/ipc/native-events", () => ({
  events: {
    itemsChanged: {
      listen: vi.fn((listener: (event: { payload: ItemsState }) => void) => {
        harness.order.push("items");
        harness.listeners.items = listener;
        return Promise.resolve(harness.stops[0]);
      }),
    },
    tabChanged: {
      listen: vi.fn((listener: (event: { payload: TabView }) => void) => {
        harness.order.push("tab");
        harness.listeners.tab = listener;
        return Promise.resolve(harness.stops[1]);
      }),
    },
    browserReturn: {
      listen: vi.fn((listener: (event: { payload: ItemsState }) => void) => {
        harness.order.push("restore");
        harness.listeners.restore = listener;
        return Promise.resolve(harness.stops[3]);
      }),
    },
    presentationTab: {
      listen: vi.fn(
        (listener: (event: { payload: { tab: TabView; active: string | null } }) => void) => {
          harness.order.push("presentation");
          harness.listeners.presentation = listener;
          return Promise.resolve(harness.stops[2]);
        },
      ),
    },
  },
}));

function revision(value: number): string {
  return value.toString(16).padStart(32, "0");
}

function tab(id: string, value: number, title = `Tab ${id}`): TabView {
  return {
    id,
    projection_revision: revision(value),
    title,
    url: `https://${id}.example/`,
    loading: false,
    can_go_back: false,
    can_go_forward: false,
    icon: null,
  };
}

describe("Svelte tab state lifecycle", () => {
  beforeEach(() => {
    vi.resetModules();
    harness.order.length = 0;
    delete harness.listeners.items;
    delete harness.listeners.tab;
    delete harness.listeners.presentation;
    harness.flushSync.mockClear();
    harness.tabsBootstrap.mockClear();
    harness.settingGet.mockReset();
    harness.settingGet.mockResolvedValue(null);
    harness.settingSet.mockClear();
    harness.tabsActivateInProfile.mockReset();
    harness.tabsActivateInProfile.mockImplementation(async () => ({
      accepted: true,
      operation_id: null,
    }));
    harness.settle.mockReset();
    harness.settle.mockImplementation(async (admission: Promise<unknown>) => {
      await admission;
      return { outcome: "applied" };
    });
    for (const stop of harness.stops) stop.mockClear();
  });

  it("installs every scoped projection listener before bootstrap and only once", async () => {
    const state = await import("../tabs.svelte");
    const first = state.init();
    const second = state.init();

    expect(first).toBe(second);
    expect(harness.order).toEqual(["items", "tab", "restore", "presentation"]);

    await first;
    expect(harness.order).toEqual(["items", "tab", "restore", "presentation", "bootstrap"]);

    state.dispose();
    state.dispose();
    expect(harness.stops.map((stop) => stop.mock.calls.length)).toEqual([1, 1, 1, 1]);
  });

  it("offers no close on the window's one empty new tab", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    const snapshot = (value: number, tabs: TabView[]): ItemsState => ({
      projection_revision: revision(value),
      profile: { id: "profile-a", name: "Personal", kind: "default" },
      spaces: [spaceFixture("space-a", "Main")],
      active_space_id: "space-a",
      nodes: [],
      tabs,
      active: tabs[0]?.id ?? null,
      split_group: null,
    });
    const empty = { ...tab("fresh", 1), url: null };
    harness.listeners.items?.({ payload: snapshot(2, [empty]) });
    expect(state.loneNewTab("fresh")).toBe(true);
    harness.listeners.items?.({ payload: snapshot(3, [tab("fresh", 3)]) });
    expect(state.loneNewTab("fresh")).toBe(false);
    harness.listeners.items?.({ payload: snapshot(4, [empty, tab("page", 4)]) });
    expect(state.loneNewTab("fresh")).toBe(false);
    state.dispose();
  });

  it("hands the address of the tab a menu was opened on to its command once", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    expect(state.takeMenuTargetUrl()).toBeNull();

    harness.listeners.items?.({
      payload: {
        projection_revision: revision(2),
        profile: { id: "profile-a", name: "Personal", kind: "default" },
        spaces: [spaceFixture("space-a", "Main")],
        active_space_id: "space-a",
        nodes: [],
        tabs: [tab("a", 2), { ...tab("b", 2), keep_alive: true, keep_alive_available: true }],
        active: "a",
        split_group: null,
      },
    });
    state.openTabMenu("b", 10, 20);

    const { commands } = await import("$shared/ipc/bindings");
    expect(commands.tabMenuPopup).toHaveBeenCalledWith(
      "b",
      10,
      20,
      expect.objectContaining({
        keep_alive: true,
        keep_alive_available: true,
        keep_alive_eligible: true,
      }),
    );

    expect(state.takeMenuTargetUrl()).toBe("https://b.example/");
    expect(state.takeMenuTargetUrl()).toBeNull();
    state.dispose();
  });

  it("does not offer Keep Alive for a private tab", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({
      payload: {
        projection_revision: revision(2),
        profile: { id: "private", name: "Private", kind: "incognito" },
        spaces: [spaceFixture("private-space", "Private")],
        active_space_id: "private-space",
        nodes: [],
        tabs: [tab("private-tab", 2)],
        active: "private-tab",
        split_group: null,
      },
    });
    const { commands } = await import("$shared/ipc/bindings");
    vi.mocked(commands.tabMenuPopup).mockClear();
    state.openTabMenu("private-tab", 10, 20);
    expect(commands.tabMenuPopup).toHaveBeenCalledWith(
      "private-tab",
      10,
      20,
      expect.objectContaining({ keep_alive_eligible: false }),
    );
    state.dispose();
  });

  it("loads and persists the Current or All Tabs filter without switching profiles", async () => {
    harness.settingGet.mockResolvedValue("current");
    const state = await import("../tabs.svelte");
    await state.init();
    await vi.waitFor(() => expect(state.sidebarTabFilter()).toBe("current"));
    state.setSidebarTabFilter("all");
    expect(state.sidebarTabFilter()).toBe("all");
    expect(harness.settingSet).toHaveBeenCalledWith("sidebar.tab-filter", "all");
    expect(harness.tabsActivateInProfile).not.toHaveBeenCalled();
    state.dispose();
  });

  it("publishes presentation state inside the synchronous Svelte flush", async () => {
    const state = await import("../tabs.svelte");
    await state.init();

    const first = tab("a", 1);
    harness.listeners.items?.({
      payload: {
        projection_revision: revision(2),
        profile: {
          id: "profile-a",
          name: "Personal",
          kind: "default",
        },
        spaces: [spaceFixture("space-a", "Main")],
        active_space_id: "space-a",
        nodes: [
          {
            id: "a",
            parent_id: null,
            section: "today",
            kind: { type: "tab", tab_id: "a" },
          },
        ],
        tabs: [first],
        active: "a",
        split_group: null,
      },
    });

    const presented = tab("a", 3, "Committed");
    harness.listeners.presentation?.({ payload: { tab: presented, active: null } });

    expect(harness.flushSync).toHaveBeenCalledOnce();
    expect(state.tabs()[0]).toBe(presented);
    expect(state.activeId()).toBeNull();

    state.dispose();
  });

  it("activates a projected foreign tab with one scoped command and no optimistic state", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({ payload: projectedSnapshot(2) });
    state.activateProjected("tab-b", "profile-b", "space-b");
    await vi.waitFor(() => expect(harness.tabsActivateInProfile).toHaveBeenCalledOnce());
    expect(harness.tabsActivateInProfile).toHaveBeenCalledWith(
      "window-a",
      "profile-a",
      revision(2),
      "profile-b",
      "tab-b",
    );
    expect(state.activeId()).toBe("tab-a");
    expect(state.profile()?.id).toBe("profile-a");
    state.dispose();
  });

  it("refuses absent targets and bounds stale projection recovery to one bootstrap", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({ payload: projectedSnapshot(2) });
    state.activateProjected("missing", "profile-b", "space-b");
    expect(harness.tabsActivateInProfile).not.toHaveBeenCalled();
    harness.settle.mockResolvedValueOnce({ outcome: "rejected" });
    state.activateProjected("tab-b", "profile-b", "space-b");
    await vi.waitFor(() => expect(harness.tabsBootstrap).toHaveBeenCalledTimes(2));
    expect(harness.tabsActivateInProfile).toHaveBeenCalledOnce();
    expect(state.activeId()).toBe("tab-a");
    state.dispose();
  });

  it("retries a still projected target once after an authoritative resync", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({ payload: projectedSnapshot(2) });
    harness.settle.mockResolvedValueOnce({ outcome: "rejected" });
    harness.tabsBootstrap.mockImplementationOnce(async () => {
      harness.listeners.items?.({ payload: projectedSnapshot(3) });
    });
    state.activateProjected("tab-b", "profile-b", "space-b");
    await vi.waitFor(() => expect(harness.tabsActivateInProfile).toHaveBeenCalledTimes(2));
    expect(harness.tabsActivateInProfile.mock.calls[0]?.[2]).toBe(revision(2));
    expect(harness.tabsActivateInProfile.mock.calls[1]?.[2]).toBe(revision(3));
    expect(state.activeId()).toBe("tab-a");
    state.dispose();
  });

  it("coalesces rapid projected clicks while an activation is unsettled", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({ payload: projectedSnapshot(2) });
    let release!: (value: { accepted: boolean; operation_id: null }) => void;
    harness.tabsActivateInProfile.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          release = resolve;
        }),
    );
    state.activateProjected("tab-b", "profile-b", "space-b");
    state.activateProjected("tab-a", "profile-a", "space-a");
    state.activateProjected("tab-c", "profile-c", "space-c");
    expect(harness.tabsActivateInProfile).toHaveBeenCalledOnce();
    release({ accepted: true, operation_id: null });
    await vi.waitFor(() => expect(harness.tabsActivateInProfile).toHaveBeenCalledTimes(2));
    expect(harness.tabsActivateInProfile.mock.calls[1]?.[4]).toBe("tab-c");
    state.dispose();
  });

  it("drops queued foreign selections when the chrome lifecycle ends", async () => {
    const state = await import("../tabs.svelte");
    await state.init();
    harness.listeners.items?.({ payload: projectedSnapshot(2) });
    let release!: (value: { accepted: boolean; operation_id: null }) => void;
    harness.tabsActivateInProfile.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          release = resolve;
        }),
    );
    state.activateProjected("tab-b", "profile-b", "space-b");
    state.activateProjected("tab-c", "profile-c", "space-c");
    state.dispose();
    release({ accepted: true, operation_id: null });
    await Promise.resolve();
    await Promise.resolve();
    expect(harness.tabsActivateInProfile).toHaveBeenCalledOnce();
  });
});

function projectedSnapshot(value: number): ItemsState {
  return {
    projection_revision: revision(value),
    profile: { id: "profile-a", name: "Personal", kind: "default" },
    spaces: [spaceFixture("space-a", "Main")],
    active_space_id: "space-a",
    nodes: [
      { id: "tab-a", parent_id: null, section: "today", kind: { type: "tab", tab_id: "tab-a" } },
    ],
    tabs: [tab("tab-a", value)],
    active: "tab-a",
    split_group: null,
    cross_profile: {
      window_id: "window-a",
      profiles: ["a", "b", "c"].map((suffix) => ({
        id: `profile-${suffix}`,
        name: `Profile ${suffix}`,
        spaces: [
          {
            id: `space-${suffix}`,
            name: "Main",
            nodes: [
              {
                id: `tab-${suffix}`,
                parent_id: null,
                section: "today",
                kind: {
                  type: "tab",
                  title: "Same title",
                  profile_id: `profile-${suffix}`,
                  space_id: `space-${suffix}`,
                  keep_alive: false,
                  icon: null,
                },
              },
            ],
          },
        ],
      })),
    },
  };
}
