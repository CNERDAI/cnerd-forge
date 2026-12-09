import fs from "node:fs";

// Lifecycle scripts receive the package-manager entry. Execute JavaScript
// through Node so a Windows .cmd shim never becomes a shell command.
export function packageRunner(
  args,
  {
    platform = process.platform,
    env = process.env,
    resolve = fs.realpathSync,
  } = {},
) {
  if (env.npm_execpath) {
    const entry = resolve(env.npm_execpath);
    if (/\.(?:cjs|mjs|js)$/i.test(entry))
      return { executable: process.execPath, args: [entry, ...args] };
    if (platform === "win32" && /\.exe$/i.test(entry))
      return { executable: entry, args };
  }
  if (platform === "win32")
    throw new Error(
      "Run this harness with pnpm qa:native so its JavaScript package-manager entry is available.",
    );
  return { executable: "pnpm", args };
}
