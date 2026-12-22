import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { expect } from "vitest";

/** Opens a document from the home page, where the app starts: the first listed, or by title. */
export async function openFromHome(title?: string | RegExp) {
  const recent = await screen.findByRole("region", { name: "Recent" });
  const [first] = title
    ? within(recent).getAllByRole("button", { name: title })
    : within(recent).getAllByRole("button");
  fireEvent.click(first);
  await waitFor(() => expect(document.querySelector("[data-home-title]")).toBeNull());
}

/** Makes a blank document from the home page, going there first if need be. */
export async function createFromHome(title: string) {
  const sidebar = screen.getByRole("complementary", { name: "Workspace" });
  fireEvent.click(within(sidebar).getByRole("button", { name: "New document" }));
  const field = await screen.findByLabelText("Document title");
  fireEvent.change(field, { target: { value: title } });
  fireEvent.submit(field.closest("form")!);
  await waitFor(() => expect(document.querySelector("[data-home-title]")).toBeNull());
}
