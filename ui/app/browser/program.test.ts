// SPDX-License-Identifier: Apache-2.0
// The page as a person meets it: served by the built program, and loaded in Chrome.
//
// `KINEGRAPH` is the path of a program that was built with the bundle. Run from the repository's root:
//
//     KINEGRAPH="$PWD/target/debug/kinegraph" pnpm --dir ui --recursive run test:program
//
// The test starts a server of that program, in development, in an empty folder of its own, where the server makes its store, and which is removed once the tests end. Where `KINEGRAPH_URL` is set, it starts none and loads the page from that address, such as a server in a cluster.
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

import { type Browser, chromium, type Page, type Route } from "playwright-core";
import { afterAll, beforeAll, expect, test } from "vitest";

const program = process.env["KINEGRAPH"];
if (program === undefined) {
  throw new Error("give the path of the built program in the variable KINEGRAPH");
}

let server: ChildProcess | undefined;
let folder: string | undefined;
let url = process.env["KINEGRAPH_URL"] ?? "";
let browser: Browser;

beforeAll(async () => {
  if (url === "") {
    folder = mkdtempSync(join(tmpdir(), "kinegraph-"));
    const started = spawn(program, ["serve", "--listen", "127.0.0.1:0"], {
      cwd: folder,
      stdio: ["ignore", "pipe", "inherit"],
    });
    server = started;
    url = address(await once(createInterface(started.stdout), "line"));
  }
  browser = await chromium.launch({ channel: "chrome" });
}, 30_000);

// Each of the three ends runs where another fails: the browser is closed, the server is stopped
// where it has not ended already, by a code or by a signal, and its folder is removed.
afterAll(async () => {
  try {
    await browser?.close();
  } finally {
    try {
      if (server !== undefined && server.exitCode === null && server.signalCode === null) {
        const ended = once(server, "exit");
        server.kill("SIGINT");
        await ended;
      }
    } finally {
      if (folder !== undefined) {
        rmSync(folder, { recursive: true, force: true });
      }
    }
  }
});

/** Returns the address that the server gives in its `ready`, the event that it writes once it listens. */
function address([line]: unknown[]): string {
  const ready: unknown = JSON.parse(String(line));
  if (typeof ready === "object" && ready !== null && "url" in ready) {
    return String(ready.url);
  }
  throw new Error(`the server's ready gives no address: ${String(line)}`);
}

/** Returns the program's description that the line of `describe` holds under `result`. */
function described(line: string): unknown {
  const said: unknown = JSON.parse(line);
  if (typeof said === "object" && said !== null && "result" in said) {
    const { result } = said;
    if (typeof result === "object" && result !== null && "program" in result) {
      return result.program;
    }
  }
  throw new Error(`the line of describe holds no program: ${line}`);
}

/** Returns what the page shows after the word `term`: the text of each element that `within` names there. */
function shown(page: Page, term: string, within = ""): Promise<string[]> {
  return page.locator(`dt:text-is("${term}") + dd ${within}`).allInnerTexts();
}

/**
 * The page shows all that the program says of itself.
 *
 * Scenario: Chrome opens the address of the running server; the command `describe` of the program is run beside it.
 *
 * Expected behavior:
 * - the page names four things: the name, the version, the licence and the contexts;
 * - what it shows of them, put together again as JSON, equals the program's description in the line that the command prints, byte for byte.
 */
test("the page shows what the program's command prints", async () => {
  const printed = execFileSync(program, ["describe"], { encoding: "utf8" });
  const page = await browser.newPage();

  await page.goto(url);
  await page.locator("dl").waitFor();

  const [name] = await shown(page, "Name");
  const [version] = await shown(page, "Version");
  const [licence] = await shown(page, "Licence");
  const contexts = await shown(page, "Contexts", "li");
  expect(await page.locator("dt").allInnerTexts()).toEqual([
    "Name",
    "Version",
    "Licence",
    "Contexts",
  ]);
  expect(JSON.stringify({ name, version, licence, contexts })).toBe(
    JSON.stringify(described(printed)),
  );
});

/**
 * A page whose call is refused, is cut off, or is answered with something else says so.
 *
 * Scenario: Chrome opens a page for each; its call is answered 503 in the first, cut off in the second, and answered 200 in the third with JSON that is no description.
 *
 * Expected behavior:
 * - each page says that the server did not say what it is; the first gives the status, and the third that the answer is no description;
 * - no field is shown.
 */
test.each<[string, (route: Route) => Promise<void>, string]>([
  ["refused", (route) => route.fulfill({ status: 503 }), "it answered 503."],
  ["cut off", (route) => route.abort(), ""],
  ["other", (route) => route.fulfill({ json: { name: "a" } }), "its answer is no description."],
])("the page says that its call was not answered: %s", async (_, answer, why) => {
  const page = await browser.newPage();
  await page.route("**/v1/describe", answer);

  await page.goto(url);

  const said = await page.getByRole("alert").innerText();
  expect(said).toContain(`The server did not say what it is: ${why}`);
  expect(await page.locator("dl").count()).toBe(0);
});
