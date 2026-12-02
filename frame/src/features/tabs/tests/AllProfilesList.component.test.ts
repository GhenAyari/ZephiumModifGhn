import { expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { userEvent } from "vitest/browser";
import type { CrossProfileSidebarProfileView } from "$shared/ipc/bindings";
import AllProfilesList from "../components/AllProfilesList.svelte";

const harness = vi.hoisted(() => ({
  active: "tab-a",
  menu: vi.fn(),
}));

vi.mock("$domain/profiles", () => ({
  profiles: { retain: vi.fn(async () => {}), release: vi.fn(), all: () => [] },
  initialsOf: (name: string) => name.slice(0, 1),
  drawn: vi.fn(),
}));

vi.mock("$domain/tabs", () => ({
  tabs: {
    activeId: () => harness.active,
    activeSpaceId: () => "space-a",
    profile: () => ({ id: "profile-a", kind: "default" }),
    tabs: () => [{ id: "tab-a", title: "Same title" }],
    openTabMenu: harness.menu,
  },
}));

const groups: CrossProfileSidebarProfileView[] = ["a", "b", "c"].map((suffix) => ({
  id: `profile-${suffix}`,
  name: "Work",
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
            keep_alive: suffix === "b",
            icon: null,
          },
        },
      ],
    },
  ],
}));

test("shows three same-title tabs with distinct trusted profile identities", async () => {
  const onSelect = vi.fn();
  const screen = await render(AllProfilesList, { groups, filter: "all", onSelect });
  const rows = screen.container.querySelectorAll("[data-cross-profile-tab-id]");
  expect(rows).toHaveLength(3);
  expect(screen.container.querySelectorAll("[data-zephium-tab-id]")).toHaveLength(0);
  expect(rows[0]?.getAttribute("data-selected")).toBe("true");
  expect(rows[1]?.getAttribute("data-selected")).toBe("false");
  expect(rows[0]?.textContent).toContain("Same title");
  expect(rows[1]?.textContent).toContain("Same title");
  expect(screen.container.querySelectorAll(".profile-suffix")).toHaveLength(3);
  expect(rows[1]?.querySelector("[aria-label='Keep Alive']")).not.toBeNull();
  expect(rows[0]?.querySelector("[aria-label='Keep Alive']")).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "Same title — Work profile-b" }));
  expect(onSelect).toHaveBeenCalledExactlyOnceWith("tab-b", "profile-b", "space-b");
  expect(rows[0]?.getAttribute("data-selected")).toBe("true");
  expect(harness.menu).not.toHaveBeenCalled();
});

test("individual profile filter hides other tabs and offers no foreign tab menu", async () => {
  harness.menu.mockClear();
  const screen = await render(AllProfilesList, {
    groups,
    filter: "profile-b",
    onSelect: vi.fn(),
  });
  expect(screen.container.querySelectorAll("[data-cross-profile-tab-id]")).toHaveLength(1);
  const button = screen.getByRole("button", { name: "Same title — Work profile-b" });
  await userEvent.click(button, { button: "right" });
  expect(harness.menu).not.toHaveBeenCalled();
});
