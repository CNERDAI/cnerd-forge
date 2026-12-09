// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { ProfileSwitcher } from "./ProfileSwitcher";

const api = vi.hoisted(() => ({
  loadAppProfile: vi.fn(),
  switchAppProfile: vi.fn(),
}));
vi.mock("../modules/core/app-profile", () => api);
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
const normal = {
  id: "normal",
  name: "Normal",
  dataDirectory: "/normal",
  canSwitch: true,
};
it("shows the actual profile and keeps it selected when a switch is cancelled", async () => {
  api.loadAppProfile.mockResolvedValue(normal);
  api.switchAppProfile.mockResolvedValue(false);
  render(<ProfileSwitcher />);
  const select = screen.getByRole("combobox", {
    name: "App profile",
  }) as HTMLSelectElement;
  await waitFor(() => expect(select.disabled).toBe(false));
  expect(select.value).toBe("normal");
  fireEvent.change(select, { target: { value: "test" } });
  await waitFor(() =>
    expect(api.switchAppProfile).toHaveBeenCalledWith("test"),
  );
  await waitFor(() => expect(select.disabled).toBe(false));
  expect(select.value).toBe("normal");
});
it("retains Test identity and reports native blockers without claiming a switch", async () => {
  api.loadAppProfile.mockResolvedValue({ ...normal, id: "test", name: "Test" });
  api.switchAppProfile.mockRejectedValue(
    "Close all live agent sessions before switching profiles.",
  );
  render(<ProfileSwitcher />);
  const select = screen.getByRole("combobox", {
    name: "App profile",
  }) as HTMLSelectElement;
  await waitFor(() => expect(select.value).toBe("test"));
  fireEvent.change(select, { target: { value: "normal" } });
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    expect.stringContaining("Close all live"),
  );
  expect(select.value).toBe("test");
  expect(select.disabled).toBe(false);
});
it("does not display Normal when native identity cannot be loaded", async () => {
  api.loadAppProfile.mockRejectedValue("Cannot read profile selection");
  render(<ProfileSwitcher />);
  await screen.findByRole("alert");
  const select = screen.getByRole("combobox") as HTMLSelectElement;
  expect(select.value).toBe("loading");
  expect(select.disabled).toBe(true);
  expect(select.selectedOptions[0].textContent).toBe("Unavailable");
});
it("keeps controls locked during restart and isolates compiled QA", async () => {
  api.loadAppProfile.mockResolvedValue(normal);
  api.switchAppProfile.mockResolvedValue(true);
  const { unmount } = render(<ProfileSwitcher />);
  const select = screen.getByRole("combobox") as HTMLSelectElement;
  await waitFor(() => expect(select.disabled).toBe(false));
  fireEvent.change(select, { target: { value: "test" } });
  await waitFor(() => expect(screen.getByText("Restarting…")).toBeTruthy());
  expect(select.disabled).toBe(true);
  unmount();
  api.loadAppProfile.mockResolvedValue({
    ...normal,
    id: "qa",
    name: "QA",
    canSwitch: false,
  });
  render(<ProfileSwitcher />);
  await waitFor(() =>
    expect((screen.getByRole("combobox") as HTMLSelectElement).value).toBe(
      "qa",
    ),
  );
  expect((screen.getByRole("combobox") as HTMLSelectElement).disabled).toBe(
    true,
  );
});
