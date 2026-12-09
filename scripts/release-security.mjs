const secretPatterns = [
  ["private key", /-----BEGIN (?:RSA |OPENSSH |EC |DSA )?PRIVATE KEY-----/g],
  ["AWS access key", /\b(?:AKIA|ASIA)[A-Z0-9]{16}\b/g],
  ["GitHub token", /\bgh[pousr]_[A-Za-z0-9]{20,}\b/g],
  ["Google API key", /\bAIza[0-9A-Za-z_-]{35}\b/g],
  ["Slack token", /\bxox[baprs]-[A-Za-z0-9-]{10,}\b/g],
  ["Stripe secret key", /\bsk_(?:live|test|proj)_[A-Za-z0-9_-]{16,}\b/g],
  ["credential embedded in URL", /https?:\/\/[^\s/:@]+:[^\s/@]+@[^\s/]+/g],
];

function isAuditedRejectionFixture(relative, label, match, text) {
  if (
    relative !== "src-tauri/src/openai_compatible_adapter.rs" ||
    label !== "credential embedded in URL"
  )
    return false;
  const fixtureUrl = ["http://", "user:secret@host:8000"].join("");
  if (match[0] !== fixtureUrl) return false;
  const lineStart = text.lastIndexOf("\n", match.index) + 1;
  const lineEnd = text.indexOf("\n", match.index);
  const line = text.slice(lineStart, lineEnd < 0 ? undefined : lineEnd).trim();
  if (line !== `assert!(normalize_base_url("${fixtureUrl}/v1").is_err());`)
    return false;
  const testBlock =
    /#\[test\]\s+fn normalizes_only_safe_v1_base_urls\(\) \{[\s\S]*?\n    \}/.exec(
      text,
    );
  const testModule = text.indexOf("#[cfg(test)]");
  return (
    testModule >= 0 &&
    testBlock?.index > testModule &&
    match.index > testBlock.index &&
    match.index < testBlock.index + testBlock[0].length
  );
}

export function secretFindings(relative, input) {
  const text = input.replace(/\r\n/g, "\n");
  const findings = [];
  for (const [label, pattern] of secretPatterns) {
    pattern.lastIndex = 0;
    for (const match of text.matchAll(pattern)) {
      if (!isAuditedRejectionFixture(relative, label, match, text)) {
        findings.push(`${label} pattern found in ${relative}`);
        break;
      }
    }
  }
  return findings;
}
