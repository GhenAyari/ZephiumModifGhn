<script lang="ts">
  import type {
    CrossProfileSidebarNodeView,
    CrossProfileSidebarProfileView,
    SidebarSectionView,
  } from "$shared/ipc/bindings";
  import { tabs } from "$domain/tabs";
  import { favicons } from "$domain/favicons";
  import { drawn, initialsOf, profiles } from "$domain/profiles";
  import FavIcon from "$shared/ui/FavIcon";
  import ProfileAvatar from "$shared/ui/ProfileAvatar";
  import Icon from "$shared/ui/Icon";
  import { Add01Icon, Folder01Icon } from "@hugeicons/core-free-icons";
  import * as m from "$shared/i18n/messages";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import { onMount } from "svelte";
  import { tabFallbackIcon } from "../lib/tab-icon";

  let { groups }: { groups: CrossProfileSidebarProfileView[] } = $props();
  const sections: SidebarSectionView[] = ["favorites", "pinned", "today"];
  const folded = new SvelteSet<string>();

  onMount(() => {
    void profiles.retain();
    return () => profiles.release();
  });

  function avatar(group: CrossProfileSidebarProfileView) {
    const profile = profiles.all().find((entry) => entry.id === group.id);
    return profile
      ? drawn(profile)
      : {
          style: "initials" as const,
          color: 0,
          symbol: 0,
          initials: initialsOf(group.name),
          src: null,
        };
  }

  function rows(nodes: CrossProfileSidebarNodeView[], section: SidebarSectionView) {
    const admitted = new SvelteMap<string, { folder: boolean; hidden: boolean }>();
    const visible: CrossProfileSidebarNodeView[] = [];
    for (const node of nodes) {
      if (node.section !== section || admitted.has(node.id)) continue;
      const parent = node.parent_id ? admitted.get(node.parent_id) : undefined;
      if (node.parent_id && !parent?.folder) continue;
      const hidden = !!parent && (parent.hidden || folded.has(node.parent_id!));
      admitted.set(node.id, { folder: node.kind.type === "folder", hidden });
      if (!hidden) visible.push(node);
    }
    return visible;
  }
</script>

<div class="cross-rail scroll-edges" data-under-panel aria-label={m.open_tabs()}>
  {#each groups as group (group.id)}
    {#each group.spaces as space (space.id)}
      <section class="cross-space" aria-label={`${group.name} · ${space.name}`}>
        <div class="identity" title={`${group.name} · ${space.name}`}>
          <ProfileAvatar view={avatar(group)} size={16} />
        </div>
        {#each sections as section (section)}
          {@const sectionRows = rows(space.nodes, section)}
          {#if sectionRows.length > 0}<div
              class="cross-section"
              role="group"
              aria-label={section === "favorites"
                ? m.essentials()
                : section === "pinned"
                  ? m.pinned_tabs()
                  : m.open_tabs()}
            >
              {#each sectionRows as node (node.id)}
                {#if node.kind.type === "folder"}
                  <button
                    type="button"
                    class="rail-mark folder"
                    aria-label={`${node.kind.name} · ${group.name} · ${space.name}`}
                    aria-expanded={!folded.has(node.id)}
                    title={`${node.kind.name} · ${group.name} · ${space.name}`}
                    onclick={() => {
                      if (folded.has(node.id)) folded.delete(node.id);
                      else folded.add(node.id);
                    }}><Icon icon={Folder01Icon} size={16} /></button
                  >
                {:else}
                  {@const tab = node.kind}
                  {@const active = tabs.activeId() === node.id}
                  <button
                    type="button"
                    class="rail-mark"
                    data-selected={active || undefined}
                    aria-current={active ? "page" : undefined}
                    aria-label={`${tab.title || m.untitled_tab()} · ${group.name} · ${space.name}`}
                    title={`${tab.title || m.untitled_tab()} · ${group.name} · ${space.name}`}
                    onclick={() => tabs.activateProjected(node.id, tab.profile_id, tab.space_id)}
                  >
                    <FavIcon
                      image={favicons.image(tab.icon)}
                      tone={favicons.tone(tab.icon)}
                      lit={active}
                      size={16}
                      fallback={tabFallbackIcon("web")}
                    />
                    <span class="profile-mark" aria-hidden="true">
                      <ProfileAvatar view={avatar(group)} size={9} />
                    </span>
                    {#if tab.keep_alive}<span class="keep-mark" aria-hidden="true"></span>{/if}
                  </button>
                {/if}
              {/each}
            </div>{/if}
        {/each}
      </section>
    {/each}
  {/each}
  <button
    type="button"
    class="rail-mark new-tab"
    title={m.new_tab()}
    aria-label={m.new_tab()}
    onclick={tabs.open}
  >
    <Icon icon={Add01Icon} size={16} />
  </button>
</div>

<style>
  .cross-rail {
    display: flex;
    flex: 1;
    min-height: 0;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    overflow-y: auto;
    padding-block: 4px 8px;
  }

  .cross-space {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--sidebar-row-gap);
    padding-block: 3px;
    border-block-end: 1px solid var(--color-border);
  }

  .cross-section {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--sidebar-row-gap);
  }

  .cross-section + .cross-section {
    padding-block-start: 3px;
    border-block-start: 1px solid var(--color-border);
  }

  .identity {
    display: grid;
    width: var(--row-sidebar);
    height: 20px;
    place-items: center;
  }

  .rail-mark {
    position: relative;
    display: grid;
    width: var(--row-sidebar);
    height: var(--row-sidebar);
    place-items: center;
    border: 0;
    border-radius: var(--radius-row);
    background: transparent;
    color: var(--color-faint);
    cursor: default;
  }

  .rail-mark:hover {
    background: var(--row-hover);
    color: var(--color-label-secondary);
  }

  .rail-mark[data-selected] {
    background: var(--row-active);
    box-shadow: var(--row-rim);
    color: var(--color-text);
  }

  .rail-mark:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }

  .profile-mark {
    position: absolute;
    inset-inline-end: 1px;
    inset-block-end: 1px;
    border-radius: 50%;
    background: var(--color-float);
  }

  .keep-mark {
    position: absolute;
    inset-inline-start: 2px;
    inset-block-end: 2px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--color-accent);
    box-shadow: 0 0 0 1px var(--color-float);
  }

  .new-tab {
    color: var(--color-muted);
  }
</style>
