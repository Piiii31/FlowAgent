import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { UndoQuestion } from "./UndoChanges";

describe("undoing what a run changed in an app", () => {
  it("says what else is lost before doing it", () => {
    const html = renderToStaticMarkup(
      <UndoQuestion name="My CRM" onYes={() => {}} onNo={() => {}} />,
    );
    expect(html).toContain("Put My CRM back as it was before this run?");
    expect(html).toContain("also your own, are lost");
    expect(html).toContain("Undo changes");
  });
});
