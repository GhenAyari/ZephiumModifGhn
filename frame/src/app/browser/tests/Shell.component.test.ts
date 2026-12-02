import "$styles/global.css";
import { afterEach, expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "svelte";
import type { SidebarNodeView } from "$shared/ipc/bindings";
import { commands } from "$shared/ipc/bindings";
import { emitNativeEvent } from "$shared/testing/native-events";
import { tabFixture, revision, spaceFixture } from "$shared/testing/fixtures";
import { tabs } from "$domain/tabs";
import { surface } from "$domain/surface";
import * as sidebar from "$session/sidebar-mode.svelte";
import Shell from "../Shell.svelte";

const native = vi.hoisted(() => ({
  activate: vi.fn(async (_id: string) => ({ accepted: true, operation_id: null })),
  run: vi.fn(async (_id: string) => ({ accepted: true, operation_id: null })),
  sidebarMode: "default",
}));

// The new tab is drawn here as on macOS; NewTabMaterial covers Windows' caption band.
vi.mock("$shared/platform", () => ({ IS_MAC: true, IS_WINDOWS: false }));
vi.mock("../WorkWorkspace.svelte", async () => await import("./StageStub.svelte"));

vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    pagePermissionCardHost: async () => {},
    runCommand: native.run.mockImplementation(async (id) => {
      emitNativeEvent("uiCommand", id);
      return { accepted: true, operation_id: null };
    }),
    tabsBootstrap: async () => {},
    tabsActivate: native.activate,
    sidebarSetWidth: async () => {},
    sidebarSetHidden: async () => {},
    settingGet: async (key) => (key === "sidebar.mode" ? native.sidebarMode : null),
    settingSet: async (key, value) => {
      if (key === "sidebar.mode") native.sidebarMode = value;
      return { accepted: true, operation_id: null };
    },
  });
});
afterEach(() => {
  surface.dispose();
  tabs.dispose();
  sidebar.setMode("default");
  native.sidebarMode = "default";
  vi.clearAllMocks();
});

test("activating either Essentials list clears the sidebar selection before native activation", async () => {
  await page.viewport(900, 640);
  await surface.init();
  await tabs.init();
  const all = ["a", "b", "e1", "e2", "e3", "e4", "e5", "e6"].map((id) =>
    tabFixture({ id, title: `Tab ${id}` }),
  );
  const nodes: SidebarNodeView[] = all.map((tab) => ({
    id: tab.id,
    parent_id: null,
    section: tab.id.startsWith("e") ? "favorites" : "today",
    kind: { type: "tab", tab_id: tab.id },
  }));
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(40),
    profile: null,
    spaces: [],
    active_space_id: null,
    nodes,
    tabs: all,
    active: "a",
    split_group: null,
  });
  const screen = await render(Shell);
  const selected = () => screen.container.querySelectorAll('[data-multi-selected="true"]');
  for (const layout of ["dock-row", "dock-stack"]) {
    screen.container
      .querySelector<HTMLButtonElement>('[data-zephium-tab-id="b"] .tab-open')!
      .dispatchEvent(new MouseEvent("click", { bubbles: true, shiftKey: true }));
    flushSync();
    expect(selected()).toHaveLength(2);
    let selectedAtActivation = -1;
    let barAtActivation = true;
    native.activate.mockImplementationOnce(async () => {
      flushSync();
      selectedAtActivation = selected().length;
      barAtActivation = screen.container.querySelector(".selection-bar") !== null;
      return { accepted: true, operation_id: null };
    });
    const tile = screen.container.querySelector<HTMLButtonElement>(
      `.${layout} .essential > button[data-plate]`,
    )!;
    expect(tile).not.toBeNull();
    tile.click();
    await expect
      .poll(() => native.activate.mock.calls.at(-1))
      .toEqual([tile.closest<HTMLElement>("[data-zephium-tab-id]")!.dataset.zephiumTabId]);
    expect(selectedAtActivation).toBe(0);
    expect(barAtActivation).toBe(false);
  }
});

test("Settings takes the whole column and returns to the same web tab", async () => {
  await surface.init();
  await tabs.init();
  const tab = tabFixture();
  const items = {
    projection_revision: revision(41),
    profile: null,
    spaces: [],
    active_space_id: null,
    nodes: [],
    tabs: [tab],
    active: tab.id,
    split_group: null,
  };
  emitNativeEvent("itemsChanged", items);
  const screen = await render(Shell);
  emitNativeEvent("uiCommand", "browser.settings");
  expect(screen.container.querySelector('[data-zephium-surface="settings"]')).not.toBeNull();
  expect(screen.container.querySelector(".settings-sidebar-navigation")).not.toBeNull();
  // Settings is the column's only content: no tab rail beside it.
  expect(screen.container.querySelector(`[data-zephium-tab-id="${tab.id}"]`)).toBeNull();
  expect(screen.container.querySelector("aside")!.style.width).not.toBe("56px");
  emitNativeEvent("browserReturn", { ...items, projection_revision: revision(42) });
  expect(screen.container.querySelector('[data-zephium-surface="browse"]')).not.toBeNull();
  const tabRows = () => screen.container.querySelectorAll(`[data-zephium-tab-id="${tab.id}"]`);
  await expect.poll(() => tabRows().length).toBe(1);
  const rows = tabRows();
  expect(rows[0]?.querySelector("[data-zephium-tab-label]")?.textContent).toBe(tab.title);
  expect(screen.container.querySelector<HTMLInputElement>("[data-zephium-address]")?.value).toBe(
    "example.com",
  );
});

test("Work keeps the column as the rail of tabs, and a tab chosen there opens over the canvas", async () => {
  await surface.init();
  await tabs.init();
  const tab = tabFixture();
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(43),
    profile: { id: "profile", name: "Personal", kind: "default" },
    spaces: [spaceFixture("space", "Home")],
    active_space_id: "space",
    nodes: [],
    tabs: [tab],
    active: tab.id,
    split_group: null,
  });
  const screen = await render(Shell);
  const column = screen.container.querySelector("aside")!;
  expect(screen.container.querySelector(".shelf")).not.toBeNull();

  emitNativeEvent("uiCommand", "browser.work");
  await expect.poll(() => column.style.width).toBe("56px");
  await expect.poll(() => screen.container.querySelector("[data-work-stage-stub]")).not.toBeNull();
  // The account closes the rail, where Browse keeps its tools.
  await expect.element(screen.getByRole("button", { name: "Account" })).toBeVisible();
  await page.viewport(900, 640);
  const rail = page.elementLocator(column);
  await rail.screenshot({ path: "../../../../../target/work-shell/rail-work.png" });
  await screen.getByRole("button", { name: "Work", exact: true }).click();
  await expect.element(screen.getByRole("button", { name: "Browse", exact: true })).toBeVisible();
  await new Promise((done) => setTimeout(done, 400));
  await rail.screenshot({ path: "../../../../../target/work-shell/rail-work-open.png" });
  await userEvent.keyboard("{Escape}");
  // The same column, not a new one: the rail, its tabs, no tool case.
  expect(screen.container.querySelector("aside")).toBe(column);
  expect(screen.container.querySelector(".shelf")).toBeNull();
  const rowSelector = `[data-zephium-tab-id="${tab.id}"] button`;
  await expect.poll(() => screen.container.querySelector(rowSelector)).not.toBeNull();
  const row = screen.container.querySelector<HTMLElement>(rowSelector)!;
  const { tabRequest } = await import("$session/work-tab.svelte");
  row.click();
  await expect.poll(() => tabRequest()?.tab).toBe(tab.id);
  expect(surface.currentPage()).toBe("work");

  emitNativeEvent("uiCommand", "browser.return");
  await expect.poll(() => screen.container.querySelector(".shelf")).not.toBeNull();
  expect(screen.container.querySelector("aside")).toBe(column);
  await expect.poll(() => screen.container.querySelector(".account-trigger")).toBeNull();
});

test("leaving Work or Settings gives back the column the window had", async () => {
  await surface.init();
  await tabs.init();
  const tab = tabFixture();
  const items = {
    projection_revision: revision(44),
    profile: { id: "profile", name: "Personal", kind: "default" as const },
    spaces: [spaceFixture("space", "Home")],
    active_space_id: "space",
    nodes: [],
    tabs: [tab],
    active: tab.id,
    split_group: null,
  };
  emitNativeEvent("itemsChanged", items);
  const screen = await render(Shell);
  const column = screen.container.querySelector("aside")!;
  const expanded = column.style.width;
  const shown = () => ({
    width: column.style.width,
    resize: !!screen.container.querySelector('[aria-label="Resize sidebar"]'),
    toggle: !!screen.container.querySelector('[aria-label="Toggle sidebar"]'),
    modes: !!screen.container.querySelector('[aria-label="Switch between Browse and Work"]'),
  });
  const browse = { width: expanded, resize: true, toggle: true, modes: true };
  expect(shown()).toEqual(browse);

  for (let round = 0; round < 2; round++) {
    emitNativeEvent("uiCommand", "browser.work");
    await expect.poll(() => column.style.width).toBe("56px");
    emitNativeEvent("uiCommand", "browser.return");
    await expect.poll(shown).toEqual(browse);
  }

  emitNativeEvent("uiCommand", "browser.settings");
  await expect
    .poll(() => screen.container.querySelector(".settings-sidebar-navigation"))
    .not.toBeNull();
  emitNativeEvent("browserReturn", { ...items, projection_revision: revision(45) });
  await expect.poll(shown).toEqual(browse);
  expect(screen.container.querySelector(".settings-sidebar-navigation")).toBeNull();
});

test.each(["default", "compact", "hidden"] as const)(
  "Settings temporarily uses the normal column and restores %s without changing its preference",
  async (mode) => {
    await page.viewport(380, 560);
    await surface.init();
    await tabs.init();
    sidebar.setMode(mode);
    const tab = tabFixture();
    emitNativeEvent("itemsChanged", {
      projection_revision: revision(46),
      profile: { id: "profile", name: "Personal", kind: "default" },
      spaces: [spaceFixture("space", "Home")],
      active_space_id: "space",
      nodes: [],
      tabs: [tab],
      active: tab.id,
      split_group: null,
    });
    const screen = await render(Shell);
    const column = screen.container.querySelector<HTMLElement>(".browser-sidebar")!;

    emitNativeEvent("uiCommand", "browser.settings");
    await expect.poll(() => column.style.width).toBe("240px");
    expect(sidebar.fullColumnShown()).toBe(true);
    expect(sidebar.sidebarMode()).toBe(mode);
    const navigation = screen.container.querySelector<HTMLElement>(".settings-sidebar-navigation")!;
    const back = screen.getByRole("button", { name: "Back to browsing" });
    await expect.element(back).toBeVisible();
    const navBounds = navigation.getBoundingClientRect();
    const backBounds = back.element().getBoundingClientRect();
    expect(backBounds.left).toBeGreaterThanOrEqual(navBounds.left);
    expect(backBounds.right).toBeLessThanOrEqual(navBounds.right);
    await page.viewport(320, 480);
    await expect
      .poll(() => {
        const currentNav = navigation.getBoundingClientRect();
        const currentBack = back.element().getBoundingClientRect();
        return currentBack.left >= currentNav.left && currentBack.right <= currentNav.right;
      })
      .toBe(true);

    await back.click();
    await expect.poll(() => surface.currentPage()).toBeNull();
    await expect.poll(sidebar.fullColumnShown).toBe(false);
    expect(sidebar.sidebarMode()).toBe(mode);
    expect(native.sidebarMode).toBe(mode);
    expect(column.style.width).toBe(mode === "compact" ? "56px" : "240px");
    await expect.poll(() => column.hasAttribute("data-hidden")).toBe(mode === "hidden");
    if (mode === "compact") {
      emitNativeEvent("uiCommand", "browser.settings");
      await expect.poll(sidebar.fullColumnShown).toBe(true);
      await screen.getByRole("button", { name: "Back to browsing" }).click();
      await expect.poll(sidebar.fullColumnShown).toBe(false);
      expect(sidebar.sidebarMode()).toBe("compact");
    }
  },
);

test("a durable sidebar preference chosen in Settings becomes the mode restored on exit", async () => {
  await surface.init();
  await tabs.init();
  sidebar.setMode("compact");
  emitNativeEvent("uiCommand", "browser.settings");
  const screen = await render(Shell);
  await expect.poll(sidebar.fullColumnShown).toBe(true);
  expect(screen.container.querySelector<HTMLElement>(".browser-sidebar")?.style.width).toBe(
    "240px",
  );

  await commands.settingSet("sidebar.mode", "default");
  sidebar.adoptMode("default");
  await expect.poll(sidebar.sidebarMode).toBe("default");
  expect(screen.container.querySelector<HTMLElement>(".browser-sidebar")?.style.width).toBe(
    "240px",
  );
  await screen.getByRole("button", { name: "Back to browsing" }).click();
  await expect.poll(() => surface.currentPage()).toBeNull();
  await expect.poll(sidebar.fullColumnShown).toBe(false);
  expect(sidebar.sidebarMode()).toBe("default");
  expect(native.sidebarMode).toBe("default");
});

test("Escape leaves Settings unless a modal or an editable control owns it", async () => {
  await surface.init();
  await tabs.init();
  sidebar.setMode("compact");
  emitNativeEvent("uiCommand", "browser.settings");
  const screen = await render(Shell);
  await expect.poll(() => sidebar.fullColumnShown()).toBe(true);
  const search = screen.container.querySelector<HTMLInputElement>(
    ".settings-sidebar-search input",
  )!;
  search.focus();
  await userEvent.keyboard("{Escape}");
  expect(surface.currentPage()).toBe("settings");
  search.blur();
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => surface.currentPage()).toBeNull();
  await expect.poll(sidebar.fullColumnShown).toBe(false);
  expect(sidebar.sidebarMode()).toBe("compact");
  expect(screen.container.querySelector(".settings-sidebar-navigation")).toBeNull();
});

test("the Compact browser header exposes an Expanded recovery toggle", async () => {
  await surface.init();
  await tabs.init();
  sidebar.setMode("compact");
  const screen = await render(Shell);
  const expand = screen.getByRole("button", { name: "Expanded" });
  await expect.element(expand).toBeVisible();
  await expand.click();
  await expect.poll(sidebar.sidebarMode).toBe("default");
  await expect.poll(() => screen.container.querySelector("aside")?.style.width).toBe("240px");
});

test("the new tab settings button opens General after another section was selected", async () => {
  await surface.init();
  await tabs.init();
  const { handleNativeSection } = await import("$features/settings");
  handleNativeSection("settings.section.newtab");
  const tab = tabFixture({ id: "new-tab", url: null });
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(50),
    profile: null,
    spaces: [],
    active_space_id: null,
    nodes: [],
    tabs: [tab],
    active: tab.id,
    split_group: null,
  });
  const screen = await render(Shell);
  await expect
    .poll(() => screen.container.querySelector('[aria-label="Customize New Tab"]'))
    .toBeTruthy();
  screen.container.querySelector<HTMLButtonElement>('[aria-label="Customize New Tab"]')!.click();
  await expect.poll(() => surface.currentPage()).toBe("settings");
  await expect.element(screen.getByRole("heading", { name: "General", exact: true })).toBeVisible();
});
