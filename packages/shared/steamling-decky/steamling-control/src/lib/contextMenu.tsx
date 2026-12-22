import { MenuItem, afterPatch, fakeRenderComponent, findModuleChild, showModal } from "@decky/ui";
import { GameSettingsModal } from "../components/GameSettingsModal";
import { t } from "../i18n";
import { findSteamPart, seesPrivateParts } from "./steamParts";

function isLibraryMenu(value: any): boolean {
  return typeof value === "function" && !!value.prototype?.BuildManageSubmenu;
}

// The webpack UI (Decky 3) exports a component that renders the menu, not the menu's own class: it
// is reached by classname marker -> `navigator:` wrapper -> fake-render, whose element type it is.
function menuBehindItsWrapper(): any {
  const menuModule = findModuleChild((mod: any) => {
    if (typeof mod !== "object" || !mod) return undefined;
    for (const prop in mod) {
      try {
        if (mod[prop]?.toString?.()?.includes("().LibraryContextMenu")) return mod;
      } catch (error) {}
    }
    return undefined;
  });
  const wrapper = menuModule && Object.values(menuModule).find((member: any) => {
    try {
      return typeof member === "function" && member.toString().includes("navigator:");
    } catch (error) {
      return false;
    }
  });
  const menu = wrapper && fakeRenderComponent(wrapper as any)?.type;
  return isLibraryMenu(menu) ? menu : undefined;
}

// Steam UI internals are unversioned: every step is guarded so a shape change costs the
// menu item, never the plugin.
export function patchLibraryContextMenu(): () => void {
  try {
    const LibraryContextMenu = seesPrivateParts ? findSteamPart(isLibraryMenu) : menuBehindItsWrapper();
    if (!LibraryContextMenu) return () => {};
    // The builder returns either a plain item array or an element with children.
    const patch = afterPatch(LibraryContextMenu.prototype, "BuildManageSubmenu", function (this: any, _args: any[], ret: any) {
      try {
        const overview = this.props?.overview;
        const appid = overview?.appid;
        if (!appid) return ret;
        const children = Array.isArray(ret) ? ret : ret?.props?.children;
        if (!Array.isArray(children)) return ret;
        if (children.some((child: any) => child?.key === "steamling-settings")) return ret;
        children.push(
          <MenuItem
            key="steamling-settings"
            onSelected={() =>
              showModal(<GameSettingsModal appid={String(appid)} name={String(overview?.display_name ?? "")} />)
            }
          >
            {t("Governor Settings")}
          </MenuItem>,
        );
      } catch (error) {}
      return ret;
    });
    return () => patch.unpatch();
  } catch (error) {
    return () => {};
  }
}
