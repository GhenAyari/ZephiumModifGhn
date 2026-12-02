import { expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { userEvent } from "vitest/browser";
import type { CrossProfileSidebarProfileView } from "$shared/ipc/bindings";
import CrossProfileTabRail from "../components/CrossProfileTabRail.svelte";

const harness = vi.hoisted(() => ({ active: "tab-a", activate: vi.fn(), open: vi.fn() }));

vi.mock("$domain/profiles", () => ({
  profiles: { retain: vi.fn(async () => {}), release: vi.fn(), all: () => [] },
  initialsOf: (name: string) => name.slice(0, 1),
  drawn: vi.fn(),
}));
vi.mock("$domain/favicons", () => ({ favicons: { image: () => null, tone: () => "mid" } }));
vi.mock("$domain/tabs", () => ({
  tabs: {
    activeId: () => harness.active,
    activateProjected: harness.activate,
    open: harness.open,
  },
}));

const groups: CrossProfileSidebarProfileView[] = ["a", "b", "c"].map((suffix) => ({
  id: `profile-${suffix}`,
  name: `Profile ${suffix.toUpperCase()}`,
  spaces: [
    {
      id: `space-${suffix}`,
      name: `Space ${suffix.toUpperCase()}`,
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

test("compact cross-profile rail keeps profile identity, Keep Alive, activation, and active-profile new tab", async () => {
  const screen = await render(CrossProfileTabRail, { groups });
  const buttons = screen.container.querySelectorAll(".rail-mark:not(.new-tab)");
  expect(buttons).toHaveLength(3);
  expect(buttons[0]?.getAttribute("aria-current")).toBe("page");
  expect(buttons[1]?.querySelector(".profile-mark")).not.toBeNull();
  expect(buttons[1]?.querySelector(".keep-mark")).not.toBeNull();
  expect(buttons[0]?.getAttribute("title")).toContain("Profile A");
  await userEvent.click(buttons[1]!);
  expect(harness.activate).toHaveBeenCalledExactlyOnceWith("tab-b", "profile-b", "space-b");
  await userEvent.click(screen.getByRole("button", { name: "New tab" }));
  expect(harness.open).toHaveBeenCalledTimes(1);
});
