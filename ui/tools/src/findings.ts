// SPDX-License-Identifier: Apache-2.0
// A finding in the form that GitHub reads, as both programs of `ui/tools/` print one:
// `::error file=<path>,line=<n>,endLine=<n>,title=<title>::<what is wrong>%0A  help: <mend>`.
//
// Each value is escaped as the form asks: in what is said, `%`, a carriage return and a line break
// as `%25`, `%0D` and `%0A`; in a property, those, and `:` and `,` as `%3A` and `%2C`. A title is
// one word, with no dot and no space: `cargo xtask verify` reads such a title as the finding's own
// word, and any other as a test or a rule of ast-grep. Every finding has its mend.

/** Returns what a finding says, escaped as the form asks. */
function said(text: string): string {
  return text.replaceAll("%", "%25").replaceAll("\r", "%0D").replaceAll("\n", "%0A");
}

/** Returns the value of a property of a finding, escaped as the form asks. */
function property(text: string): string {
  return said(text).replaceAll(":", "%3A").replaceAll(",", "%2C");
}

/** Returns a finding at a line of a file, the first by default: what is wrong, then its mend. */
export function finding(path: string, title: string, says: string, help: string, line = 1): string {
  const at = `file=${property(path)},line=${line},endLine=${line},title=${property(title)}`;
  return `::error ${at}::${said(says)}%0A  help: ${said(help)}`;
}
