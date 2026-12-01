<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import type {
    CrossProfileSidebarNodeView,
    CrossProfileSidebarProfileView,
    SidebarSectionView,
  } from "$shared/ipc/bindings";
  import { drawn, initialsOf, profiles } from "$domain/profiles";
  import { tabs } from "$domain/tabs";
  import * as m from "$shared/i18n/messages";
  import ProfileAvatar from "$shared/ui/ProfileAvatar";

  let {
    groups,
    filter,
    onSelect,
  }: {
    groups: CrossProfileSidebarProfileView[];
    filter: string;
    onSelect: (id: string, profile: string, space: string) => void;
  } = $props();

  onMount(() => {
    void profiles.retain();
    return () => profiles.release();
  });

  const shown = $derived(filter === "all" ? groups : groups.filter((group) => group.id === filter));
  const folded = new SvelteSet<string>();
  const sections: SidebarSectionView[] = ["favorites", "pinned", "today"];

  function rows(nodes: CrossProfileSidebarNodeView[], section: SidebarSectionView) {
    const admitted = new SvelteMap<string, { depth: number; hidden: boolean; folder: boolean }>();
    const visible: { node: CrossProfileSidebarNodeView; depth: number }[] = [];
    for (const node of nodes) {
      if (node.section !== section || admitted.has(node.id)) continue;
      const parent = node.parent_id === null ? null : admitted.get(node.parent_id);
      if (node.parent_id !== null && (!parent || !parent.folder)) continue;
      const depth = parent ? parent.depth + 1 : 0;
      if (depth > 64) continue;
      const hidden = !!parent && (parent.hidden || folded.has(node.parent_id!));
      admitted.set(node.id, { depth, hidden, folder: node.kind.type === "folder" });
      if (!hidden) visible.push({ node, depth });
    }
    return visible;
  }

  function avatar(group: CrossProfileSidebarProfileView) {
    const entry = profiles.all().find((profile) => profile.id === group.id);
    return entry
      ? drawn(entry)
      : {
          style: "initials" as const,
          color: 0,
          symbol: 0,
          initials: initialsOf(group.name),
          src: null,
        };
  }

  function title(id: string, fallback: string) {
    return tabs.tabs().find((tab) => tab.id === id)?.title ?? fallback;
  }

  function menu(event: MouseEvent, id: string, profile: string, space: string) {
    event.preventDefault();
    if (
      tabs.profile()?.id === profile &&
      tabs.activeSpaceId() === space &&
      tabs.tabs().some((tab) => tab.id === id)
    )
      tabs.openTabMenu(id, event.clientX, event.clientY);
  }
</script>

<div class="all-scroller scroll-edges" data-under-panel>
  {#each shown as group (group.id)}
    <section class="profile-group" aria-label={`${group.name} ${group.id}`}>
      <h2 class="profile-head">
        <ProfileAvatar view={avatar(group)} size={18} />
        <span class="profile-name">{group.name}</span>
        <span class="profile-suffix">{group.id.slice(-4)}</span>
      </h2>
      {#each group.spaces as space (space.id)}
        <section class="space-group" aria-label={space.name}>
          <h3 class="space-head">{space.name}</h3>
          {#each sections as section (section)}
            {#if space.nodes.some((node) => node.section === section)}
              <div class="section-head">
                {section === "favorites"
                  ? m.essentials()
                  : section === "pinned"
                    ? m.pinned_tabs()
                    : m.open_tabs()}
              </div>
              <ul aria-label={`${group.name} ${space.name}`}>
                {#each rows(space.nodes, section) as { node, depth } (node.id)}
                  {#if node.kind.type === "folder"}
                    <li>
                      <button
                        type="button"
                        class="folder-row"
                        style:padding-inline-start={`${8 + Math.min(depth, 8) * 13}px`}
                        aria-expanded={!folded.has(node.id)}
                        onclick={() =>
                          folded.has(node.id) ? folded.delete(node.id) : folded.add(node.id)}
                        >{node.kind.name}</button
                      >
                    </li>
                  {:else}
                    {@const tab = node.kind}
                    <li
                      class="profile-tab"
                      data-selected={tabs.activeId() === node.id}
                      data-cross-profile-tab-id={node.id}
                    >
                      <button
                        type="button"
                        class="tab-open"
                        style:padding-inline-start={`${8 + Math.min(depth, 8) * 13}px`}
                        aria-current={tabs.activeId() === node.id ? "page" : undefined}
                        aria-label={`${title(node.id, tab.title)} — ${group.name} ${group.id}`}
                        title={`${group.name} (${group.id}) · ${space.name}`}
                        onclick={() => onSelect(node.id, tab.profile_id, tab.space_id)}
                        oncontextmenu={(event) =>
                          menu(event, node.id, tab.profile_id, tab.space_id)}
                      >
                        <ProfileAvatar view={avatar(group)} size={16} />
                        <span class="tab-title">{title(node.id, tab.title)}</span>
                        {#if tab.keep_alive}
                          <span
                            class="keep-alive-indicator"
                            title="Keep Alive"
                            aria-label="Keep Alive">●</span
                          >
                        {/if}
                      </button>
                    </li>
                  {/if}
                {/each}
              </ul>
            {/if}
          {/each}
        </section>
      {/each}
    </section>
  {/each}
</div>

<style>
  .all-scroller {
    min-height: 0;
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 4px var(--sidebar-inset) 8px;
  }

  .profile-group + .profile-group {
    margin-block-start: 12px;
  }

  .profile-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    font-size: var(--sidebar-row-text);
    color: var(--color-text);
    font-weight: 600;
  }

  .profile-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .profile-suffix {
    margin-inline-start: auto;
    color: var(--color-muted);
    font-size: 10px;
    font-weight: 400;
  }

  .space-group {
    margin-block-start: 4px;
  }

  .space-head,
  .section-head {
    padding: 4px 8px;
    color: var(--color-muted);
    font-size: 11px;
    font-weight: 500;
  }

  .section-head {
    padding-block-start: 6px;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--sidebar-row-gap);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .profile-tab,
  li {
    min-width: 0;
  }

  .profile-tab {
    height: var(--row-sidebar);
    border-radius: var(--radius-row);
    color: var(--color-label-secondary);
  }

  .profile-tab:hover {
    background: var(--row-hover);
    color: var(--color-text);
  }

  .profile-tab[data-selected="true"] {
    background: var(--row-active);
    box-shadow: var(--row-rim);
    color: var(--color-text);
  }

  .tab-open,
  .folder-row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 100%;
    min-width: 0;
    border: 0;
    border-radius: inherit;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: var(--sidebar-row-text);
    text-align: start;
    cursor: default;
  }

  .tab-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .keep-alive-indicator {
    flex: none;
    color: var(--color-accent);
    font-size: 8px;
  }

  .folder-row {
    height: var(--row-sidebar);
    color: var(--color-muted);
  }

  .tab-open:focus-visible,
  .folder-row:focus-visible {
    outline-offset: -2px;
  }
</style>
