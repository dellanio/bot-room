import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { AppContext } from "../context";
import { initialLive } from "../live";
import { t } from "../strings";
import { fakeFetch, json, owner } from "../test-utils";
import { initTheme } from "../theme";
import type { Member } from "../types";
import { Manage } from "./Manage";

/** A gerência com um dono de verdade no contexto: a foto enviada volta para a tela. */
function Harness({ start }: { start: Member }) {
  const [me, setMe] = useState(start);
  return (
    <MemoryRouter initialEntries={["/aparencia"]}>
      <AppContext.Provider value={{ live: initialLive, dispatch: () => undefined, me, onAuthLost: () => undefined, onMeChanged: setMe }}>
        <Routes>
          <Route path="/aparencia" element={<Manage tab="appearance" />} />
        </Routes>
      </AppContext.Provider>
    </MemoryRouter>
  );
}

function server() {
  return fakeFetch((c) => {
    if (c.method === "PUT" && c.url === "/api/v1/members/1/avatar") return json({ ...owner, avatar_url: "/avatars/abc.webp" });
    if (c.method === "DELETE" && c.url === "/api/v1/members/1/avatar") return json({ ...owner, avatar_url: null });
    return undefined;
  });
}

const png = (name = "eu.png", type = "image/png", size = 10) => new File([new Uint8Array(size)], name, { type });

beforeEach(() => {
  localStorage.clear();
  initTheme();
});
afterEach(() => vi.unstubAllGlobals());

describe("aparência", () => {
  it("is_a_tab_of_the_settings_area", () => {
    server();
    render(<Harness start={owner} />);
    const tabs = within(screen.getByRole("navigation", { name: t.manage.sections }));
    expect(tabs.getAllByRole("link").map((a) => a.textContent)).toEqual([t.manage.general, t.nav.bots, t.manage.audit, t.manage.server, t.manage.appearance]);
    expect(tabs.getByRole("link", { current: "page" })).toHaveTextContent(t.manage.appearance);
    expect(screen.getByRole("heading", { level: 1, name: t.manage.appearance })).toBeInTheDocument();
  });

  it("offers_the_five_themes_with_cobalt_selected", () => {
    server();
    render(<Harness start={owner} />);
    const group = within(screen.getByRole("radiogroup", { name: t.appearance.theme }));
    const radios = group.getAllByRole("radio");
    expect(radios.map((r) => r.getAttribute("value"))).toEqual(["obsidian-amber", "obsidian-violet", "graphite-moss", "midnight-cobalt", "porcelain-glass"]);
    expect(group.getByRole("radio", { name: /Midnight Cobalt/ })).toBeChecked();
    expect(group.getByRole("radio", { name: new RegExp(`Porcelain Glass.*${t.appearance.light}`) })).not.toBeChecked();
  });

  it("picking_a_theme_applies_it_at_once_and_remembers_it", async () => {
    server();
    render(<Harness start={owner} />);
    await userEvent.click(screen.getByRole("radio", { name: /Obsidian & Amber/ }));
    expect(document.documentElement.dataset.theme).toBe("obsidian-amber");
    expect(localStorage.getItem("botroom.theme")).toBe("obsidian-amber");
    expect(screen.getByRole("radio", { name: /Obsidian & Amber/ })).toBeChecked();
  });

  it("owner_sends_a_photo_and_sees_it_in_place_of_the_initials", async () => {
    const s = server();
    render(<Harness start={owner} />);
    const photo = within(screen.getByRole("region", { name: t.appearance.photo }));
    expect(photo.queryByRole("button", { name: t.appearance.photoRemove })).toBeNull();
    expect(document.querySelector("[data-avatar]")).toBeNull();

    await userEvent.upload(screen.getByLabelText(t.appearance.photoChoose), png());
    await waitFor(() => expect(document.querySelector("[data-avatar]")).toHaveAttribute("src", "/avatars/abc.webp"));
    expect(s.wrote().map((c) => `${c.method} ${c.url}`)).toEqual(["PUT /api/v1/members/1/avatar"]);

    await userEvent.click(photo.getByRole("button", { name: t.appearance.photoRemove }));
    await waitFor(() => expect(document.querySelector("[data-avatar]")).toBeNull());
    expect(s.wrote().at(-1)?.method).toBe("DELETE");
  });

  it("refuses_a_file_that_is_not_a_small_image_without_calling_the_server", async () => {
    const s = server();
    render(<Harness start={owner} />);
    const input = screen.getByLabelText(t.appearance.photoChoose);
    await userEvent.upload(input, png("grande.png", "image/png", 2 * 1024 * 1024 + 1));
    expect(await screen.findByRole("alert")).toHaveTextContent(t.bots.avatarBad);
    await userEvent.upload(input, png("texto.txt", "text/plain"), { applyAccept: false });
    expect(s.wrote()).toEqual([]);
  });
});
