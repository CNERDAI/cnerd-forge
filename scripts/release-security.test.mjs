import assert from "node:assert/strict";
import { test } from "node:test";
import { secretFindings } from "./release-security.mjs";

const adapter = "src-tauri/src/openai_compatible_adapter.rs";
const fixtureUrl = ["http://", "user:secret@host:8000/v1"].join("");
const fixture = `#[cfg(test)]
mod tests {
    #[test]
    fn normalizes_only_safe_v1_base_urls() {
        assert!(normalize_base_url("${fixtureUrl}").is_err());
    }
}
`;

test("allows only the reviewed rejection assertion, including Windows line endings", () => {
  assert.deepEqual(secretFindings(adapter, fixture), []);
  assert.deepEqual(
    secretFindings(adapter, fixture.replaceAll("\n", "\r\n")),
    [],
  );
});

test("rejects the same credential URL outside the exact test/file/assertion", () => {
  for (const [filename, text] of [
    ["src/other.ts", fixture],
    [adapter, `const URL: &str = "${fixtureUrl}";`],
    [adapter, fixture.replace("#[cfg(test)]", "")],
    [
      adapter,
      fixture.replace("normalizes_only_safe_v1_base_urls", "other_test"),
    ],
    [adapter, fixture.replace(".is_err()", ".is_ok()")],
    [
      adapter,
      fixture.replace(fixtureUrl, fixtureUrl.replace("secret", "changed")),
    ],
    [adapter, fixture + `const URL: &str = "${fixtureUrl}";`],
  ])
    assert.equal(secretFindings(filename, text).length, 1);
});

test("a reviewed fixture never suppresses another credential match in the file", () => {
  const other = ["https://", "someone:password@example.invalid/v1"].join("");
  assert.equal(secretFindings(adapter, fixture + other).length, 1);
});

test("retains each high-signal secret detector without printing matched secrets", () => {
  for (const secret of [
    ["-----BEGIN ", "PRIVATE KEY-----"].join(""),
    "AK" + "IA" + "A".repeat(16),
    "gh" + "p_" + "a".repeat(24),
    "AI" + "za" + "a".repeat(35),
    "xox" + "b-" + "a".repeat(20),
    "sk_" + "live_" + "a".repeat(24),
  ]) {
    const findings = secretFindings("source.txt", secret);
    assert.equal(findings.length, 1);
    assert.equal(findings[0].includes(secret), false);
  }
});
