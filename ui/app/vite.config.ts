// SPDX-License-Identifier: Apache-2.0
// Builds the page into `ui/bundle/files/`, from which the program embeds it.
import { defineConfig } from "vite";

export default defineConfig({
  build: {
    outDir: "../bundle/files",
    // The folder is outside the app's own, and Vite empties no such folder unless told to.
    emptyOutDir: true,
    // The notices of the packages that the page bundles, with their licences' texts, which the program's notices end with.
    license: { fileName: "licenses.md" },
  },
});
