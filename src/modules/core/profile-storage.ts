// Keep existing Normal keys intact. Test and compiled QA never reuse Normal UI state.
let activeProfile = "normal";
export function setStorageProfile(profile: "normal" | "test" | "qa") {
  activeProfile = profile;
}
function key(value: string) {
  return activeProfile === "normal"
    ? value
    : `cnerd:profile:${activeProfile}:${value}`;
}
export const profileStorage = {
  getItem: (value: string) => window.localStorage.getItem(key(value)),
  setItem: (value: string, data: string) =>
    window.localStorage.setItem(key(value), data),
};
