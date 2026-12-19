import { page } from "vitest/browser";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { createRoot, Root } from "react-dom/client";
import { createMemoryRouter, RouterProvider } from "react-router-dom";
import { RouteErrorPage } from "@/app/RouteErrorPage";
import { ApiError } from "@/lib/api/openapiClient";
import { TestProviders } from "@/test/renderWithProviders";
import { i18next } from "@/language/i18n";

let root: Root | null = null;

const renderRouteThatThrows = (error: unknown) => {
  const Broken = () => {
    throw error;
  };
  const router = createMemoryRouter([{ path: "/", element: <Broken />, errorElement: <RouteErrorPage /> }]);
  const container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
  root.render(
    <TestProviders>
      <RouterProvider router={router} />
    </TestProviders>
  );
};

describe("RouteErrorPage", () => {
  beforeEach(async () => {
    await i18next.changeLanguage("en");
  });

  afterEach(() => {
    root?.unmount();
    root = null;
    document.body.innerHTML = "";
  });

  it("says the controller is unavailable when the gateway answers 502", async () => {
    renderRouteThatThrows(new ApiError(502, ""));

    await expect.element(page.getByRole("heading", { name: "Controller unavailable" })).toBeInTheDocument();
    await expect.element(page.getByRole("button", { name: "Try again" })).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("Unexpected Application Error");
  });

  it("shows a neutral error page for a bug in the page", async () => {
    renderRouteThatThrows(new TypeError("x is undefined"));

    await expect.element(page.getByRole("heading", { name: "Something went wrong" })).toBeInTheDocument();
  });
});
