import { describe, expect, test } from "vitest";
import { makeProject } from "../test/fixtures";
import { foldText, matchesQuery } from "./matches";

const bilisim = makeProject({
  name: "bilişim sistemleri analizi ve tasarımı",
  description: "Course project",
  tags: ["okul"],
});
const brainscans = makeProject({ name: "brainscans", description: "Brain MRI Tumor Detection", tags: ["ML", "python"] });

describe("foldText", () => {
  test("lowercases and drops accents, including Turkish dotless and dotted i", () => {
    expect(foldText("Bilişim")).toBe("bilisim");
    expect(foldText("BİLİŞİM")).toBe("bilisim");
    expect(foldText("tasarımı")).toBe("tasarimi");
    expect(foldText("Çağrı Öğün")).toBe("cagri ogun");
  });
});

describe("matchesQuery", () => {
  test("an empty or blank query matches everything", () => {
    expect(matchesQuery(brainscans, "")).toBe(true);
    expect(matchesQuery(brainscans, "   ")).toBe(true);
  });

  test("matches name, description, or a Tag, ignoring case", () => {
    expect(matchesQuery(brainscans, "BRAIN")).toBe(true);
    expect(matchesQuery(brainscans, "tumor")).toBe(true);
    expect(matchesQuery(brainscans, "ml")).toBe(true);
    expect(matchesQuery(brainscans, "rust")).toBe(false);
  });

  test("Turkish text matches with or without Turkish letters", () => {
    expect(matchesQuery(bilisim, "bilişim")).toBe(true);
    expect(matchesQuery(bilisim, "BİLİŞİM")).toBe(true);
    expect(matchesQuery(bilisim, "bilisim")).toBe(true);
    expect(matchesQuery(bilisim, "tasarımı")).toBe(true);
  });

  test("every word must match somewhere", () => {
    expect(matchesQuery(brainscans, "brain python")).toBe(true);
    expect(matchesQuery(brainscans, "brain rust")).toBe(false);
  });
});
