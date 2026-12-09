import {
  guardAllows,
  type GuardVerdict,
} from "../modules/core/navigation-guard";
import { ChevronDown } from "lucide-react";
import { useEffect, useState } from "react";
import {
  loadAppProfile,
  switchAppProfile,
  type AppProfileInfo,
  type AppProfileId,
} from "../modules/core/app-profile";

export function ProfileSwitcher({
  onBeforeSwitch,
}: { onBeforeSwitch?: () => GuardVerdict } = {}) {
  const [profile, setProfile] = useState<AppProfileInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let disposed = false;
    void loadAppProfile()
      .then((value) => {
        if (!disposed) setProfile(value);
      })
      .catch((e: unknown) => {
        if (!disposed) setError(String(e));
      });
    return () => {
      disposed = true;
    };
  }, []);

  async function switchTo(target: AppProfileId) {
    if (!profile || busy || target === profile.id) return;
    if (onBeforeSwitch && !(await guardAllows(onBeforeSwitch()))) return;
    setBusy(true);
    setError(null);
    try {
      const restarting = await switchAppProfile(target);
      if (!restarting) setBusy(false);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <div
      className="app-profile-control"
      data-profile={profile?.id ?? "unknown"}
      data-tauri-drag-region="false"
    >
      <label className="app-profile-label">
        <span>{busy ? "Restarting…" : "Profile"}</span>
        <select
          aria-label="App profile"
          title={
            profile
              ? `${profile.name} profile · ${profile.dataDirectory}`
              : "Loading app profile"
          }
          value={profile?.id ?? "loading"}
          disabled={!profile || busy || !profile.canSwitch}
          onChange={(event) =>
            void switchTo(event.target.value as AppProfileId)
          }
        >
          {!profile && (
            <option value="loading">
              {error ? "Unavailable" : "Loading…"}
            </option>
          )}
          {profile?.id === "qa" ? (
            <option value="qa">QA</option>
          ) : (
            <>
              <option value="normal">Normal</option>
              <option value="test">Test</option>
            </>
          )}
        </select>
        <ChevronDown
          className="app-profile-chevron"
          size={12}
          aria-hidden="true"
        />
      </label>
      {error && (
        <div className="app-profile-error" role="alert">
          <span>{error}</span>
          <button
            className="button button-secondary"
            type="button"
            onClick={() => setError(null)}
          >
            Dismiss
          </button>
        </div>
      )}
    </div>
  );
}
