// The app's own commands (src-tauri/src/lib.rs). The page never makes a
// network request itself and never holds the account token.
import { invoke } from "@tauri-apps/api/core";

const call = (cmd, args) => invoke(cmd, args).catch((e) => Promise.reject(new Error(String(e?.message || e))));

export const getAccount = () => call("account");
export const signInStart = () => call("sign_in_start");
export const openSignInPage = () => call("open_sign_in_page");
export const signInPoll = () => call("sign_in_poll");
export const signOut = () => call("sign_out");
export const getNews = () => call("news");
export const getChangelog = () => call("changelog");
export const getAddonStatus = () => call("addon_status");
export const installAddon = () => call("addon_install");
export const gameInstalled = () => call("game_installed");
export const openGame = () => call("open_game");
export const pickPack = () => call("pack_pick");
export const incomingPack = () => call("pack_incoming");
export const sendPack = () => call("pack_send");
export const openPackSite = (url) => call("open_pack_site", { url });
export const uiReady = (screen) => call("ui_ready", { screen }).catch(() => {});

export function when(iso) {
  const t = Date.parse(iso || "");
  if (!Number.isFinite(t)) return "";
  const days = Math.floor((Date.now() - t) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}

export function megabytes(bytes) {
  if (!Number.isFinite(bytes)) return "";
  return bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** The name to show: a Bedrock account's name is "." + gamertag in Breeze. */
export function shownName(account) {
  if (!account) return "";
  return account.edition === "bedrock" ? account.username.replace(/^\./, "") : account.username;
}
