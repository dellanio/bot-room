import { DEFAULT_THEME, THEMES, currentTheme, initTheme, setTheme } from "./theme";

beforeEach(() => {
  localStorage.clear();
  delete document.documentElement.dataset.theme;
});

describe("temas", () => {
  it("five_themes_with_cobalt_as_default", () => {
    expect(THEMES.map((t) => t.id)).toEqual(["obsidian-amber", "obsidian-violet", "graphite-moss", "midnight-cobalt", "porcelain-glass"]);
    expect(THEMES.map((t) => t.name)).toEqual(["Obsidian & Amber", "Obsidian Violet", "Graphite & Moss", "Midnight Cobalt", "Porcelain Glass"]);
    expect(DEFAULT_THEME).toBe("midnight-cobalt");
    expect(THEMES.filter((t) => t.light).map((t) => t.id)).toEqual(["porcelain-glass"]);
  });

  it("first_visit_gets_the_default_theme", () => {
    expect(initTheme()).toBe("midnight-cobalt");
    expect(document.documentElement.dataset.theme).toBe("midnight-cobalt");
  });

  it("choice_is_applied_at_once_and_survives_a_reload", () => {
    initTheme();
    setTheme("porcelain-glass");
    expect(document.documentElement.dataset.theme).toBe("porcelain-glass");
    expect(currentTheme()).toBe("porcelain-glass");

    delete document.documentElement.dataset.theme;
    expect(initTheme()).toBe("porcelain-glass");
    expect(document.documentElement.dataset.theme).toBe("porcelain-glass");
  });

  it("unknown_stored_theme_falls_back_to_the_default", () => {
    localStorage.setItem("botroom.theme", "neon-pink");
    expect(initTheme()).toBe("midnight-cobalt");
    expect(setTheme("outro")).toBe("midnight-cobalt");
  });
});
