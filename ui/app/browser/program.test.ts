// SPDX-License-Identifier: Apache-2.0
// The page as a person meets it: served by the built program, and loaded in Chrome.
//
// `KINEGRAPH` is the path of a program that was built with the bundle. Run from the repository's root:
//
//     KINEGRAPH="$PWD/target/debug/kinegraph" pnpm --dir ui --recursive run test:program
//
// The test starts a server of that program. Where `KINEGRAPH_URL` is set, it starts none and loads the page from that address, such as a server in a cluster.
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";

import { type Browser, chromium, type Page } from "playwright-core";
import { afterAll, beforeAll, expect, test } from "vitest";

const program = process.env["KINEGRAPH"];
if (program === undefined) {
  throw new Error("give the path of the built program in the variable KINEGRAPH");
}

let server: ChildProcess | undefined;
let url = process.env["KINEGRAPH_URL"] ?? "";
let browser: Browser;

beforeAll(async () => {
  if (url === "") {
    const started = spawn(program, ["serve", "--listen", "127.0.0.1:0"], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    server = started;
    const [line] = await once(createInterface(started.stdout), "line");
    url = JSON.parse(line).url;
  }
  browser = await chromium.launch({ channel: "chrome" });
}, 30_000);

afterAll(async () => {
  await browser?.close();
  server?.kill("SIGINT");
});

/** Returns what the page shows after the word `term`: the text of each element that `within` names there. */
async function shown(page: Page, term: string, within = ""): Promise<string[]> {
  return page.locator(`dt:text-is("${term}") + dd ${within}`).allInnerTexts();
}

/**
 * The page shows all that the program says of itself.
 *
 * Scenario: Chrome opens the address of the running server; the command `describe` of the program is run beside it.
 *
 * Expected behavior:
 * - the page names three things: the name, the version and the contexts;
 * - what it shows of them, put together again as one line of JSON, equals what the command prints, byte for byte.
 */
test("the page shows what the program's command prints", async () => {
  const described = execFileSync(program, ["describe"], { encoding: "utf8" });
  const page = await browser.newPage();

  await page.goto(url);
  await page.locator("dl").waitFor();

  const [name] = await shown(page, "Name");
  const [version] = await shown(page, "Version");
  const contexts = await shown(page, "Contexts", "li");
  expect(await page.locator("dt").allInnerTexts()).toEqual(["Name", "Version", "Contexts"]);
  expect(`${JSON.stringify({ name, version, contexts })}\n`).toBe(described);
});

/**
 * A page whose call is refused, or never answered, says so.
 *
 * Scenario: Chrome opens the page twice; its call is answered 503 the first time, and cut off the second.
 *
 * Expected behavior:
 * - each time the page says that the server did not say what it is, and the first time it gives the status;
 * - no field is shown.
 */
test("the page says that its call was refused", async () => {
  const page = await browser.newPage();
  const call = "**/v1/describe";
  const alert = page.getByRole("alert");

  await page.route(call, (route) => route.fulfill({ status: 503 }));
  await page.goto(url);
  const refused = await alert.innerText();
  await page.unroute(call);
  await page.route(call, (route) => route.abort());
  await page.goto(url);
  const cut = await alert.innerText();

  expect(refused).toBe("The server did not say what it is: it answered 503.");
  expect(cut).toContain("The server did not say what it is: ");
  expect(await page.locator("dl").count()).toBe(0);
});
