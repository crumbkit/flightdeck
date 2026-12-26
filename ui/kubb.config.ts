import { type WireTypes, wireTypes } from "@crumbkit/ui/kubb";
import { defineConfig } from "kubb";

// `pnpm run schemas` writes the zod schema of each document that the page
// reads under src/api/generated/, from the JSON Schema that flightdeck
// publishes for it. `pnpm run schemas --check` writes nothing and fails when
// a generated file is edited, missing or left over.

/** Returns the entry of one schema file, whose zod schemas go in `folder`. */
function document(folder: string, root: string, file: string): ReturnType<typeof wireTypes> {
  const options: WireTypes = {
    schema: `../tests/golden/schemas/${file}`,
    root,
    // Kubb deletes every other file in this folder.
    output: `src/api/generated/${folder}`,
    // The package module that sets zod up to run jitless before any schema
    // is built (EMB-6).
    importPath: "@crumbkit/web/zod",
    // The page drops a field that it does not know, so an open tab outlives
    // an upgrade of the server that adds one.
    looseObjects: true,
  };
  return wireTypes(options);
}

// The server sends the lists in their `--full` form, whose schema is in full/.
export default defineConfig([
  document("projects-list", "ProjectsList", "full/flightdeck-projects-list-v1.json"),
  document("projects-show", "ProjectsShow", "flightdeck-projects-show-v1.json"),
  document("workflows-list", "WorkflowsList", "full/flightdeck-workflows-list-v1.json"),
  document("workflows-show", "WorkflowsShow", "flightdeck-workflows-show-v1.json"),
  document("workspaces-list", "WorkspacesList", "full/flightdeck-workspaces-list-v1.json"),
  document("workspaces-show", "WorkspacesShow", "flightdeck-workspaces-show-v1.json"),
]);
