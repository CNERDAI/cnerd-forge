import { invoke } from "@tauri-apps/api/core";
import { setStorageProfile } from "./profile-storage";

export type AppProfileId = "normal" | "test";
export interface AppProfileInfo {
  id: AppProfileId | "qa";
  name: string;
  dataDirectory: string;
  canSwitch: boolean;
}

export async function loadAppProfile(): Promise<AppProfileInfo> {
  const profile = await invoke<AppProfileInfo>("get_app_profile");
  setStorageProfile(profile.id);
  return profile;
}
export function switchAppProfile(profile: AppProfileId): Promise<boolean> {
  return invoke<boolean>("switch_app_profile", { profile });
}
