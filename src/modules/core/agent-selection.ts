import type { AgentProfile } from "./types";

export type AgentCatalogStatus = "loading" | "ready" | "error";
export type ProfileSelectionPreference = "preserve" | "default";

export function resolveLaunchProfileId(
  profiles: AgentProfile[],
  currentProfileId: string | null,
  preference: ProfileSelectionPreference,
): string | null {
  const activeProfiles = profiles.filter(
    (profile) => profile.state === "active",
  );
  if (preference === "preserve" && currentProfileId) {
    const currentProfile = activeProfiles.find(
      (profile) => profile.id === currentProfileId,
    );
    if (currentProfile) return currentProfile.id;
  }
  return (
    activeProfiles.find((profile) => profile.isDefault)?.id ??
    activeProfiles[0]?.id ??
    null
  );
}
